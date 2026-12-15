//! Copying the command: pbcopy where there is one, else tmux's buffer (which tmux passes to the
//! outer terminal's clipboard), else OSC 52 to the terminal itself. One of two places this crate
//! starts a process (ssh is the other): argv, never a shell string; every child capped at
//! CHILD_TIMEOUT and its stderr kept, so a failure is reported with what the child said. The
//! tests put stub pbcopy and pbpaste first on PATH.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// --- Constants ---

/// A clipboard program that takes longer than this is killed and counts as failed.
pub const CHILD_TIMEOUT: Duration = Duration::from_secs(2);

// --- Helpers ---

/// Whether `program` is an executable file on PATH (no `which` process).
pub fn on_path(program: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else { return false };
    std::env::split_paths(&path).any(|dir| {
        std::fs::metadata(dir.join(program)).is_ok_and(|m| {
            use std::os::unix::fs::PermissionsExt;
            m.is_file() && m.permissions().mode() & 0o111 != 0
        })
    })
}

/// A child's failure, as a log record names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub cmd: String,
    pub reason: String,
}

/// Runs argv with `input` on its stdin; returns its stdout, or why it failed (the exit code and
/// the head of its stderr, a timeout, or a spawn error).
pub fn run_capture(argv: &[&str], input: Option<&str>) -> Result<String, Failure> {
    let failure = |reason: String| Failure { cmd: argv.join(" "), reason };
    let mut child = Command::new(argv[0])
        .args(&argv[1..])
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| failure(format!("spawn: {e}")))?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        let _ = stdin.write_all(text.as_bytes());
    }
    let deadline = Instant::now() + CHILD_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(failure(format!("timed out after {} s", CHILD_TIMEOUT.as_secs())));
            }
            Err(e) => return Err(failure(format!("wait: {e}"))),
        }
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut stdout);
    }
    if let Some(mut err) = child.stderr.take() {
        let _ = err.read_to_string(&mut stderr);
    }
    if status.success() {
        return Ok(stdout);
    }
    let head: String = stderr.lines().next().unwrap_or("").chars().take(200).collect();
    Err(failure(format!("rc={} stderr={head}", status.code().unwrap_or(-1))))
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

// --- The two operations ---

/// What a copy did: the OSC 52 sequence to write to the terminal when no program took the text,
/// and the failures met on the way (logged once the screen is left).
pub struct Copied {
    pub osc52: Option<String>,
    pub failures: Vec<Failure>,
}

pub fn copy(text: &str) -> Copied {
    let mut failures = Vec::new();
    if on_path("pbcopy") {
        match run_capture(&["pbcopy"], Some(text)) {
            Ok(_) => return Copied { osc52: None, failures },
            Err(f) => failures.push(f),
        }
    }
    if std::env::var_os("TMUX").is_some() && on_path("tmux") {
        match run_capture(&["tmux", "load-buffer", "-w", "-"], Some(text)) {
            Ok(_) => return Copied { osc52: None, failures },
            Err(f) => failures.push(f),
        }
    }
    Copied { osc52: Some(format!("\x1b]52;c;{}\x07", base64(text.as_bytes()))), failures }
}

/// Whether the clipboard holds `text` now; false where there is no pbpaste or it fails.
pub fn holds(text: &str) -> bool {
    on_path("pbpaste") && run_capture(&["pbpaste"], None).is_ok_and(|out| out.trim_end_matches('\n') == text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_pads() {
        assert_eq!(base64(b"ssh"), "c3No");
        assert_eq!(base64(b"ss"), "c3M=");
        assert_eq!(base64(b"s"), "cw==");
    }

    #[test]
    fn a_failing_child_names_its_code_and_stderr() {
        let failure = run_capture(&["sh", "-c", "echo nope >&2; exit 3"], None).unwrap_err();
        assert_eq!(failure.reason, "rc=3 stderr=nope");
    }

    #[test]
    fn a_missing_program_is_a_spawn_failure() {
        // a spawn error where the kernel refuses the exec; a failing child where a spawn helper runs it
        let reason = run_capture(&["/nonexistent/tunnel-test"], None).unwrap_err().reason;
        assert!(reason.starts_with("spawn:") || reason.starts_with("rc="), "{reason}");
    }
}
