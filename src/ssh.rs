//! The tunnel's ssh: spawned from the one argv the command is printed from, with BatchMode so a
//! password prompt fails at once instead of hiding behind the portal. One of two places this
//! crate starts a process (clipboard.rs is the other). The guard's Drop ends ssh on every way
//! out: q, Esc, Ctrl-C, TERM, HUP, a return, a panic's unwind.

use crate::model::Tunnel;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// --- Constants ---

/// After SIGTERM, how long ssh has to exit before SIGKILL.
const TERM_GRACE: Duration = Duration::from_millis(500);

// --- Helpers ---

/// ssh's argv: the printed command with `-o BatchMode=yes` after `ssh`.
pub fn spawn_argv(t: &Tunnel) -> Vec<String> {
    let mut argv = t.ssh_argv();
    argv.splice(1..1, ["-o".to_string(), "BatchMode=yes".to_string()]);
    argv
}

/// How ssh is attached: under the portal its stderr is kept for the log; in the foreground
/// (off a terminal) it writes to ours.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Attach {
    Captured,
    Foreground,
}

pub struct Ssh {
    child: Child,
    stderr: Arc<Mutex<String>>,
    reader: Option<JoinHandle<()>>,
    status: Option<ExitStatus>,
}

impl Ssh {
    /// Starts ssh in its own process group, so a Ctrl-C at the terminal reaches tunnel, which
    /// then ends ssh itself, rather than ssh dying first and looking like a failure.
    pub fn spawn(t: &Tunnel, attach: Attach) -> std::io::Result<Ssh> {
        let argv = spawn_argv(t);
        let mut command = Command::new(&argv[0]);
        command.args(&argv[1..]).stdin(Stdio::null());
        if attach == Attach::Captured {
            command.stdout(Stdio::null()).stderr(Stdio::piped()).process_group(0);
        }
        let mut child = command.spawn()?;
        let stderr = Arc::new(Mutex::new(String::new()));
        let reader = child.stderr.take().map(|mut pipe| {
            let sink = Arc::clone(&stderr);
            std::thread::spawn(move || {
                let mut text = String::new();
                let _ = pipe.read_to_string(&mut text);
                if let Ok(mut s) = sink.lock() {
                    s.push_str(&text);
                }
            })
        });
        Ok(Ssh { child, stderr, reader, status: None })
    }

    /// ssh's exit status once it has exited on its own; None while it runs.
    pub fn exited(&mut self) -> Option<ExitStatus> {
        if self.status.is_none() {
            self.status = self.child.try_wait().ok().flatten();
        }
        self.status
    }

    /// Waits for ssh (the foreground case).
    pub fn wait(&mut self) -> Option<ExitStatus> {
        if self.status.is_none() {
            self.status = self.child.wait().ok();
        }
        self.status
    }

    /// What ssh wrote to stderr, once it has exited (the reader has then seen EOF).
    pub fn stderr(&mut self) -> String {
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        self.stderr.lock().map(|s| s.trim_end().to_string()).unwrap_or_default()
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for Ssh {
    /// TERM, a short grace, then KILL; always reaped, so no ssh and no zombie is left.
    fn drop(&mut self) {
        if self.exited().is_some() {
            return;
        }
        unsafe { libc::kill(self.child.id() as i32, libc::SIGTERM) };
        let deadline = Instant::now() + TERM_GRACE;
        while Instant::now() < deadline {
            if self.exited().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Mode;

    #[test]
    fn batch_mode_follows_ssh() {
        let t = Tunnel {
            mode: Mode::R,
            local_port: 8080,
            remote_port: 3000,
            target: "10.0.0.5".into(),
            here: "laptop".into(),
            host: "server".into(),
            ssh_host: "user@example.invalid".into(),
        };
        assert_eq!(
            spawn_argv(&t).join(" "),
            "ssh -o BatchMode=yes -N -o ExitOnForwardFailure=yes -o ServerAliveInterval=30 -R 127.0.0.1:3000:10.0.0.5:8080 user@example.invalid"
        );
    }
}
