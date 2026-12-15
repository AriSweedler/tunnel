//! `tunnel open --execute` off a terminal (ssh in the foreground), against tests/stubs/ssh first
//! on PATH: the argv ssh gets, ssh's own failure reported, and no ssh left after a signal.
//! The portal's path (on a terminal) is checked in a private tmux server: docs/SPEC.md § Tests.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn stub_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tunnel-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tunnel(dir: &PathBuf, mode: &str, target: &str, stub_mode: &str) -> Command {
    let stubs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/stubs");
    let mut command = Command::new(env!("CARGO_BIN_EXE_tunnel"));
    command
        .args(["open", "--mode", mode, "--local-port", "8080", "--remote-port", "3000", "--host-name", "server", "--here", "laptop"])
        .args(["--ssh-host", "user@example.invalid", "--target", target, "--execute"])
        .env("PATH", format!("{}:/usr/bin:/bin", stubs.display()))
        .env("STUB_DIR", dir)
        .env("STUB_MODE", stub_mode)
        .env_remove("DRY_RUN")
        .stdin(Stdio::null());
    command
}

fn wait_for(path: &PathBuf) -> String {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Ok(text) = std::fs::read_to_string(path) {
            if !text.is_empty() {
                return text.trim().to_string();
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{} never appeared", path.display());
}

fn alive(pid: i32) -> bool {
    unsafe { libc::kill(pid, 0) == 0 }
}

#[test]
fn argv_for_l_and_r() {
    for (mode, target, forward) in [("L", "localhost", "-L 127.0.0.1:8080:localhost:3000"), ("R", "10.0.0.5", "-R 127.0.0.1:3000:10.0.0.5:8080")] {
        let dir = stub_dir(&format!("argv-{mode}"));
        let mut child = tunnel(&dir, mode, target, "hold").stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        let argv = wait_for(&dir.join("argv"));
        assert_eq!(argv, format!("-o BatchMode=yes -N -o ExitOnForwardFailure=yes -o ServerAliveInterval=30 {forward} user@example.invalid"));
        unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
        child.wait().unwrap();
    }
}

#[test]
fn a_signal_leaves_no_ssh() {
    for (sig, code) in [(libc::SIGTERM, 143), (libc::SIGHUP, 129), (libc::SIGINT, 0)] {
        let dir = stub_dir(&format!("signal-{sig}"));
        let child = tunnel(&dir, "L", "localhost", "hold").stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let pid: i32 = wait_for(&dir.join("pid")).parse().unwrap();
        assert!(alive(pid));
        unsafe { libc::kill(child.id() as i32, sig) };
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(code), "signal {sig}");
        assert!(!alive(pid), "the stub ssh {pid} outlived tunnel after signal {sig}");
        assert!(String::from_utf8_lossy(&out.stdout).contains("dry_run=0"));
    }
}

#[test]
fn ssh_failing_at_once_is_reported() {
    let dir = stub_dir("fail");
    let out = tunnel(&dir, "L", "localhost", "fail").output().unwrap();
    assert_eq!(out.status.code(), Some(255));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("rc='255'"), "{stderr}");
    assert!(stderr.contains("Address already in use"), "ssh's own stderr reaches ours: {stderr}");
}

#[test]
fn the_dry_run_opens_nothing() {
    let dir = stub_dir("dry");
    let out = tunnel(&dir, "L", "localhost", "hold").env("DRY_RUN", "1").output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).ends_with("dry_run=1\n"));
    assert!(!dir.join("argv").exists(), "a dry run started ssh");
}
