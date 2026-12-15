//! The live portal: a frame every 100 ms, keys and clicks read raw, signals through a pipe, and
//! the terminal restored by Drop guards on every way out.

use super::terminal::{self, RawMode};
use crate::clipboard;
use crate::log;
use crate::model::Tunnel;
use crate::render::{render, render_ansi, CommandStyle, Session, View, FLASH_FRAMES};
use crate::ssh::Ssh;
use std::time::{Duration, Instant};

pub const FRAME: Duration = Duration::from_millis(100);
/// The clipboard is asked whether it holds the command every this many frames, not every one:
/// asking costs a process.
pub const CLIPBOARD_EVERY: u64 = 10;
/// How long a lone Esc waits for the rest of a sequence before it counts as Esc.
const ESC_WAIT_MS: i32 = 20;

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    Quit,
    Copy,
    ToggleColors,
    /// A left click on this 1-based screen row.
    Click(usize),
    /// An Esc that may be the start of a sequence still arriving.
    LoneEsc,
}

/// The events in what stdin delivered. A mouse report is `ESC [ < button ; x ; y M`; other
/// escape sequences (arrows, a release) are skipped.
pub fn parse_input(bytes: &[u8]) -> Vec<Event> {
    let mut events = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'q' | b'Q' => events.push(Event::Quit),
            b'\r' | b'\n' | b'c' => events.push(Event::Copy),
            b'k' => events.push(Event::ToggleColors),
            0x1b => {
                if i + 1 == bytes.len() {
                    events.push(Event::LoneEsc);
                } else if bytes[i + 1] == 0x1b {
                    events.push(Event::Quit);
                    i += 1;
                } else {
                    // a sequence: up to its final byte (0x40..0x7e after the introducer)
                    let start = i + 1;
                    let mut end = start + 1;
                    while end < bytes.len() && !(0x40..=0x7e).contains(&bytes[end]) {
                        end += 1;
                    }
                    let seq = &bytes[start..end.min(bytes.len())];
                    let last = bytes.get(end).copied();
                    if let (Some(b'M'), Some(body)) = (last, seq.strip_prefix(b"[<")) {
                        let fields: Vec<usize> = std::str::from_utf8(body).unwrap_or("").split(';').filter_map(|f| f.parse().ok()).collect();
                        if let [0, _x, y] = fields[..] {
                            events.push(Event::Click(y));
                        }
                    }
                    i = end;
                }
            }
            _ => {}
        }
        i += 1;
    }
    events
}

struct Screen;

impl Drop for Screen {
    fn drop(&mut self) {
        terminal::leave_screen();
    }
}

fn read_fd(fd: i32, buffer: &mut [u8]) -> isize {
    unsafe { libc::read(fd, buffer.as_mut_ptr().cast(), buffer.len()) }
}

fn poll_one(fd: i32, millis: i32) -> bool {
    let mut pfd = [libc::pollfd { fd, events: libc::POLLIN, revents: 0 }];
    unsafe { libc::poll(pfd.as_mut_ptr(), 1, millis) > 0 }
}

/// How the portal ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Ended {
    /// The person (q, Esc, Ctrl-C) or a signal ended it; the exit code.
    Code(i32),
    /// ssh exited on its own while the portal ran.
    SshExited,
}

/// The portal: `tunnel preview` with no ssh, `tunnel open --execute` with the ssh it watches.
/// q, Esc or Ctrl-C ends it at once. What went wrong while the screen was up (a clipboard
/// program that failed) is logged once it is left.
pub fn run(t: &Tunnel, command: CommandStyle, ssh: Option<&mut Ssh>) -> Ended {
    let mut failures: Vec<clipboard::Failure> = Vec::new();
    let code = portal(t, command, ssh, &mut failures);
    failures.dedup();
    for f in &failures {
        log::warn("a clipboard program failed; fell back to the next way to copy", &[("cmd", &f.cmd), ("reason", &f.reason)]);
    }
    code
}

fn portal(t: &Tunnel, mut command: CommandStyle, mut ssh: Option<&mut Ssh>, failures: &mut Vec<clipboard::Failure>) -> Ended {
    let session = if ssh.is_some() { Session::Tunnel } else { Session::Preview };
    let signal_fd = terminal::install_signal_pipe(&[libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGWINCH]);
    // Dropped in reverse: the screen is left, then the terminal's modes come back.
    let _raw = RawMode::enter();
    terminal::enter_screen();
    let _screen = Screen;

    let line = t.command_line();
    let mut phase: u64 = 0;
    let mut clip_ok = false;
    let mut flash_until: u64 = 0;
    let mut last_size: Option<(usize, usize)> = None;
    let mut buffer = [0u8; 256];
    loop {
        if ssh.as_mut().is_some_and(|child| child.exited().is_some()) {
            return Ended::SshExited;
        }
        if phase.is_multiple_of(CLIPBOARD_EVERY) {
            clip_ok = clipboard::holds(&line);
        }
        let size = terminal::size();
        let view = View { width: size.columns, height: Some(size.rows), phase, clipboard: clip_ok, flash: phase < flash_until, command, session };
        let frame = render(t, &view);
        if last_size != Some((size.columns, size.rows)) {
            terminal::clear(); // resized: start from a blank screen, no leftovers
            last_size = Some((size.columns, size.rows));
        }
        terminal::draw(&frame.rows.iter().map(render_ansi).collect::<Vec<_>>());
        phase += 1;

        let deadline = Instant::now() + FRAME;
        'wait: loop {
            let wait = deadline.saturating_duration_since(Instant::now());
            let mut fds = [
                libc::pollfd { fd: libc::STDIN_FILENO, events: libc::POLLIN, revents: 0 },
                libc::pollfd { fd: signal_fd, events: libc::POLLIN, revents: 0 },
            ];
            let ready = unsafe { libc::poll(fds.as_mut_ptr(), 2, wait.as_millis() as i32) };
            if ready <= 0 {
                if ready < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                break;
            }
            if fds[1].revents & libc::POLLIN != 0 {
                let n = read_fd(signal_fd, &mut buffer);
                let signals = &buffer[..n.max(0) as usize];
                for &sig in signals {
                    match sig as i32 {
                        libc::SIGINT => return Ended::Code(0),
                        libc::SIGTERM => return Ended::Code(143),
                        libc::SIGHUP => return Ended::Code(129),
                        _ => {}
                    }
                }
                if !signals.is_empty() {
                    break 'wait; // WINCH: redraw at the new size now
                }
            }
            if fds[0].revents & (libc::POLLIN | libc::POLLHUP) != 0 {
                let n = read_fd(libc::STDIN_FILENO, &mut buffer);
                if n <= 0 {
                    return Ended::Code(0); // stdin is gone
                }
                let mut input = buffer[..n as usize].to_vec();
                let mut events = parse_input(&input);
                if events.last() == Some(&Event::LoneEsc) {
                    if poll_one(libc::STDIN_FILENO, ESC_WAIT_MS) {
                        let more = read_fd(libc::STDIN_FILENO, &mut buffer);
                        input.extend_from_slice(&buffer[..more.max(0) as usize]);
                        events = parse_input(&input);
                    }
                    if events.last() == Some(&Event::LoneEsc) {
                        return Ended::Code(0); // Esc on its own quits; a mouse report is Esc and more
                    }
                }
                let mut redraw = false;
                for event in events {
                    let copy = match event {
                        Event::Quit => return Ended::Code(0),
                        Event::LoneEsc => false,
                        Event::ToggleColors => {
                            command = if command == CommandStyle::Keyed { CommandStyle::Plain } else { CommandStyle::Keyed };
                            redraw = true;
                            false
                        }
                        Event::Copy => true,
                        Event::Click(row) => frame.box_rows.contains(&row.saturating_sub(1)),
                    };
                    if copy {
                        let copied = clipboard::copy(&line);
                        if let Some(osc) = copied.osc52 {
                            terminal::write(&osc);
                        }
                        failures.extend(copied.failures);
                        clip_ok = true;
                        flash_until = phase + FLASH_FRAMES;
                        redraw = true;
                    }
                }
                if redraw {
                    break 'wait;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        assert_eq!(parse_input(b"q"), vec![Event::Quit]);
        assert_eq!(parse_input(b"\r"), vec![Event::Copy]);
        assert_eq!(parse_input(b"c"), vec![Event::Copy]);
        assert_eq!(parse_input(b"\x1b"), vec![Event::LoneEsc]);
        assert_eq!(parse_input(b"\x1b\x1b"), vec![Event::Quit]);
    }

    #[test]
    fn clicks() {
        assert_eq!(parse_input(b"\x1b[<0;12;5M"), vec![Event::Click(5)]);
        assert_eq!(parse_input(b"\x1b[<0;12;5m"), vec![]); // a release
        assert_eq!(parse_input(b"\x1b[<2;12;5M"), vec![]); // another button
        assert_eq!(parse_input(b"\x1b[A"), vec![]); // an arrow
        assert_eq!(parse_input(b"\x1b[<0;1;3M\x1b[<0;1;3mq"), vec![Event::Click(3), Event::Quit]);
    }
}
