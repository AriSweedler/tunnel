//! tunnel: an ssh -L/-R tunnel drawn as a turning portal. Arguments, prerequisites, the dry-run
//! gate and the three commands; the frame is render/'s, the live loop tui/'s.

mod clipboard;
mod log;
mod model;
mod render;
mod ssh;
mod tui;

use model::{Mode, Tunnel};
use render::{render, render_ansi, render_plain, CommandStyle, View, C_NOTE};
use std::process::exit;
use tui::terminal;

// --- Constants ---

const COMMANDS: [&str; 3] = ["paint", "preview", "open"];
/// Exit codes: 0 done (a dry run included), 1 a failure at run time, 2 bad arguments or a
/// missing prerequisite. A preview ended by SIGTERM or SIGHUP exits 143 or 129.
const EXIT_USAGE: i32 = 2;
const MAX_SIZE: usize = 1000;

fn help() -> String {
    let tty = unsafe { libc::isatty(libc::STDOUT_FILENO) != 0 } && std::env::var_os("NO_COLOR").is_none();
    let (green, bold, rst) = if tty { ("\x1b[32m", "\x1b[1m", "\x1b[0m") } else { ("", "", "") };
    format!(
        "\
{green}tunnel{rst} — an ssh -L/-R tunnel drawn as a turning portal: the command, the machines it joins, a key

{bold}Usage:{rst}
  tunnel paint   --mode L|R --local-port X --remote-port Y --host-name NAME [options]
  tunnel preview --mode L|R --local-port X --remote-port Y --host-name NAME [options]
  tunnel open    --mode L|R --local-port X --remote-port Y --host-name NAME [--execute]

{bold}Commands:{rst}
  paint     print one frame and exit; colored only on a terminal (or with --color)
  preview   the live portal, full screen, with no ssh: Enter, c or a click on the box copies the
            command, k toggles its key colors, q, Esc or Ctrl-C ends it
  open      a dry run: print the comment and the raw ssh command that opens this tunnel, and
            dry_run=1; with --execute, run ssh (BatchMode) under the live portal until q,
            Esc or Ctrl-C closes it; off a terminal, ssh in the foreground

{bold}The tunnel:{rst}
  --mode L             ssh -L: a client here hits localhost:X; it comes out on the host at TARGET:Y
  --mode R             ssh -R: a client on the host hits its localhost:Y; it comes out here at TARGET:X
  --local-port X       the port on this machine
  --remote-port Y      the port on the remote host
  --host-name NAME     the remote host's name, as the diagram shows it
  --ssh-host USER@HOST what ssh connects to (default: NAME)
  --target HOST        where the far end connects, as that end sees it (default localhost)
  --here NAME          this machine's name (default: the hostname up to its first dot)

{bold}paint:{rst}
  --width W            lay out for W columns, 10-{MAX_SIZE} (default: the terminal's, else 80)
  --height H           a screen H rows high, with the footer in the card's bottom edge
                       (default: the card just tall enough, no footer)
  --phase N            the frame number: swirl, pulse, packet and spinner (default 0)
  --clipboard          the footer says the clipboard holds the command
  --flash              the command shows inverted, as just after a copy
  --color              color even off a terminal
  --svg                the frame as an SVG picture (a dark terminal, cell-exact), for screenshots

{bold}paint and preview:{rst}
  --plain-command      the command without the key's colors

{bold}open:{rst}
  --execute            open the tunnel; without it, or with --dry-run or DRY_RUN=1, a dry run
  --dry-run            the default, said explicitly; wins over --execute

  -h, --help           this help

{bold}Output:{rst}
  paint     the frame's rows on stdout
  open      the grey '# run on HERE' comment, the one-line ssh command, then dry_run=1|0
            (with --execute, printed once the portal is left, so they stay in scrollback)
  logs      [LEVEL] message | key='value' on stderr"
    )
}

// --- Helpers ---

/// Logs the error, prints the help to stderr, and exits 2.
fn usage_error(message: &str, pairs: &[(&str, &str)]) -> ! {
    log::err(message, pairs);
    eprintln!("{}", help());
    exit(EXIT_USAGE)
}

fn hostname() -> String {
    let mut buffer = [0u8; 256];
    if unsafe { libc::gethostname(buffer.as_mut_ptr().cast(), buffer.len()) } != 0 {
        return "this-machine".into();
    }
    let end = buffer.iter().position(|&b| b == 0).unwrap_or(buffer.len());
    let name = String::from_utf8_lossy(&buffer[..end]).to_string();
    name.split('.').next().unwrap_or("this-machine").to_string()
}

struct Args {
    command: String,
    tunnel: Tunnel,
    width: Option<usize>,
    height: Option<usize>,
    phase: u64,
    clipboard: bool,
    flash: bool,
    color: bool,
    svg: bool,
    plain_command: bool,
    execute: bool,
    dry_run: bool,
}

fn parse_port(text: &str, flag: &str) -> u16 {
    text.parse::<u16>().ok().filter(|p| *p > 0).unwrap_or_else(|| usage_error("not a port", &[("flag", flag), ("value", text), ("valid", "1-65535")]))
}

fn parse_size(text: &str, flag: &str, min: usize) -> usize {
    let valid = format!("{min}-{MAX_SIZE}");
    text.parse::<usize>()
        .ok()
        .filter(|n| (min..=MAX_SIZE).contains(n))
        .unwrap_or_else(|| usage_error("out of range", &[("flag", flag), ("value", text), ("valid", &valid)]))
}

fn parse_mode(text: &str) -> Mode {
    match text {
        "L" => Mode::L,
        "R" => Mode::R,
        _ => usage_error("unknown mode", &[("mode", text), ("valid_modes", "L, R")]),
    }
}

/// Parse, then validate: every flag known, every value in range, the tunnel complete.
fn parse(arguments: &[String]) -> Args {
    let Some(command) = arguments.first() else { usage_error("a command is required", &[("valid_commands", &COMMANDS.join(", "))]) };
    if !COMMANDS.contains(&command.as_str()) {
        usage_error("unknown command", &[("command", command), ("valid_commands", &COMMANDS.join(", "))]);
    }
    let mut mode = None;
    let (mut local_port, mut remote_port) = (None, None);
    let (mut host, mut ssh_host, mut here) = (None, None, None);
    let mut target = "localhost".to_string();
    let (mut width, mut height, mut phase) = (None, None, 0u64);
    let (mut clipboard, mut flash, mut color, mut svg, mut plain_command, mut execute, mut dry_run) = (false, false, false, false, false, false, false);
    let mut rest = arguments[1..].iter();
    while let Some(flag) = rest.next() {
        let mut value = || -> String { rest.next().cloned().unwrap_or_else(|| usage_error("a flag needs a value", &[("flag", flag)])) };
        match flag.as_str() {
            "-h" | "--help" => {
                println!("{}", help());
                exit(0);
            }
            "--mode" => mode = Some(parse_mode(&value())),
            "--local-port" => local_port = Some(parse_port(&value(), flag)),
            "--remote-port" => remote_port = Some(parse_port(&value(), flag)),
            "--host-name" => host = Some(value()),
            "--ssh-host" => ssh_host = Some(value()),
            "--target" => target = value(),
            "--here" => here = Some(value()),
            "--width" => width = Some(parse_size(&value(), flag, 10)),
            "--height" => height = Some(parse_size(&value(), flag, 1)),
            "--phase" => {
                let text = value();
                phase = text.parse().unwrap_or_else(|_| usage_error("not a frame number", &[("flag", flag), ("value", &text)]));
            }
            "--clipboard" => clipboard = true,
            "--flash" => flash = true,
            "--color" => color = true,
            "--svg" => svg = true,
            "--plain-command" => plain_command = true,
            "--execute" => execute = true,
            "--dry-run" => dry_run = true,
            _ => usage_error("unknown flag", &[("flag", flag)]),
        }
    }
    let Some(mode) = mode else { usage_error("--mode is required", &[("valid_modes", "L, R")]) };
    let (Some(local_port), Some(remote_port)) = (local_port, remote_port) else {
        usage_error("--local-port and --remote-port are required", &[("local_port", &format!("{local_port:?}")), ("remote_port", &format!("{remote_port:?}"))])
    };
    let Some(host) = host.filter(|h| !h.is_empty()) else { usage_error("--host-name is required", &[]) };
    if target.is_empty() {
        usage_error("--target is empty", &[("target", "")]);
    }
    Args {
        command: command.clone(),
        tunnel: Tunnel { mode, local_port, remote_port, target, here: here.unwrap_or_else(hostname), ssh_host: ssh_host.unwrap_or_else(|| host.clone()), host },
        width,
        height,
        phase,
        clipboard,
        flash,
        color,
        svg,
        plain_command,
        execute,
        dry_run,
    }
}

fn command_style(args: &Args) -> CommandStyle {
    if args.plain_command {
        return CommandStyle::Plain;
    }
    CommandStyle::Keyed
}

/// The mutation gate of /ari-skill-shellscripts: a dry run unless --execute is on this command
/// line; --dry-run, or an inherited DRY_RUN other than empty or 0, wins over --execute.
fn is_dry_run(args: &Args) -> bool {
    let inherited = std::env::var("DRY_RUN").ok().filter(|v| !v.is_empty() && v != "0");
    if args.execute && (args.dry_run || inherited.is_some()) {
        log::warn("Dry run wins over --execute", &[("dry_run_flag", &args.dry_run.to_string()), ("DRY_RUN", inherited.as_deref().unwrap_or(""))]);
        return true;
    }
    !args.execute
}

// --- Commands ---

fn paint(args: &Args) -> i32 {
    let on_terminal = terminal::is_terminal(libc::STDOUT_FILENO);
    let width = args.width.unwrap_or_else(|| if on_terminal { terminal::size().columns } else { 80 });
    let view = View {
        width,
        height: args.height,
        phase: args.phase,
        clipboard: args.clipboard,
        flash: args.flash,
        command: command_style(args),
        session: render::Session::Preview,
    };
    let frame = render(&args.tunnel, &view);
    if args.svg {
        print!("{}", render::svg::render_svg(&frame.rows));
        return 0;
    }
    let color = on_terminal || args.color;
    let lines: Vec<String> = frame.rows.iter().map(|row| if color { render_ansi(row) } else { render_plain(row) }).collect();
    println!("{}", lines.join("\n"));
    0
}

fn preview(args: &Args) -> i32 {
    let missing: Vec<&str> =
        [("stdin", libc::STDIN_FILENO), ("stdout", libc::STDOUT_FILENO)].iter().filter(|(_, fd)| !terminal::is_terminal(*fd)).map(|(name, _)| *name).collect();
    if !missing.is_empty() {
        log::err("preview needs a terminal; run it in one, or use paint", &[("not_a_terminal", &missing.join(", "))]);
        return EXIT_USAGE;
    }
    match tui::live::run(&args.tunnel, command_style(args), None) {
        tui::live::Ended::Code(code) => code,
        tui::live::Ended::SshExited => 1,
    }
}

/// The grey comment and the one-line command: printed before a dry run's result, and again
/// once the portal is left so they stay in scrollback.
fn print_command(t: &Tunnel) {
    let comment = t.run_comment();
    if terminal::is_terminal(libc::STDOUT_FILENO) {
        println!("\x1b[38;5;{C_NOTE}m{comment}\x1b[0m");
    } else {
        println!("{comment}");
    }
    println!("{}", t.command_line());
}

/// ssh exited on its own (a taken port under ExitOnForwardFailure, a refused key): its code and
/// what it said, then a non-zero exit (ssh's own code when it has one).
fn report_ssh_exit(child: &mut ssh::Ssh) -> i32 {
    let status = child.wait();
    let code = status.and_then(|s| s.code());
    let stderr = child.stderr();
    let rc = code.map(|c| c.to_string()).unwrap_or_else(|| format!("{status:?}"));
    log::err("ssh exited; the tunnel is closed. Its stderr follows", &[("rc", &rc)]);
    log::err_lines(&stderr);
    code.filter(|c| *c != 0).unwrap_or(1)
}

/// Off a terminal: no portal; ssh in the foreground, its stderr ours, until it exits or a
/// signal ends tunnel (which then ends ssh).
fn open_foreground(t: &Tunnel) -> i32 {
    let signal_fd = terminal::install_signal_pipe(&[libc::SIGINT, libc::SIGTERM, libc::SIGHUP]);
    let mut child = match ssh::Ssh::spawn(t, ssh::Attach::Foreground) {
        Ok(child) => child,
        Err(e) => {
            log::err("ssh did not start", &[("error", &e.to_string())]);
            return 1;
        }
    };
    log::info("Tunnel open in the foreground", &[("pid", &child.pid().to_string())]);
    loop {
        if let Some(status) = child.exited() {
            log::err("ssh exited; the tunnel is closed", &[("rc", &status.code().map(|c| c.to_string()).unwrap_or_else(|| format!("{status:?}")))]);
            println!("dry_run=0");
            return status.code().filter(|c| *c != 0).unwrap_or(1);
        }
        let mut fds = [libc::pollfd { fd: signal_fd, events: libc::POLLIN, revents: 0 }];
        if unsafe { libc::poll(fds.as_mut_ptr(), 1, 100) } > 0 {
            let mut sig = [0u8; 16];
            let n = unsafe { libc::read(signal_fd, sig.as_mut_ptr().cast(), sig.len()) };
            if n > 0 {
                drop(child);
                log::info("Tunnel closed", &[("signal", &sig[0].to_string())]);
                println!("dry_run=0");
                return match sig[0] as i32 {
                    libc::SIGTERM => 143,
                    libc::SIGHUP => 129,
                    _ => 0,
                };
            }
        }
    }
}

/// A dry run unless --execute: the comment, the command, dry_run=1. With --execute, ssh runs
/// under the portal for as long as the tunnel is open.
fn open(args: &Args) -> i32 {
    let t = &args.tunnel;
    let dry_run = is_dry_run(args);
    let line = t.command_line();
    if !clipboard::on_path("ssh") {
        log::err("missing prerequisite: ssh is not on PATH; install OpenSSH", &[("missing", "ssh")]);
        return EXIT_USAGE;
    }
    if dry_run {
        log::info("Dry run: the default; nothing will open", &[("rerun", "--execute")]);
        log::info("would run", &[("cmd", &ssh::spawn_argv(t).join(" "))]);
        print_command(t);
        println!("dry_run=1");
        return 0;
    }
    let on_terminal = terminal::is_terminal(libc::STDOUT_FILENO) && terminal::is_terminal(libc::STDIN_FILENO);
    if !on_terminal {
        print_command(t);
        return open_foreground(t);
    }
    let mut child = match ssh::Ssh::spawn(t, ssh::Attach::Captured) {
        Ok(child) => child,
        Err(e) => {
            log::err("ssh did not start", &[("cmd", &line), ("error", &e.to_string())]);
            return 1;
        }
    };
    let ended = tui::live::run(t, command_style(args), Some(&mut child));
    print_command(t);
    match ended {
        tui::live::Ended::SshExited => {
            let code = report_ssh_exit(&mut child);
            println!("dry_run=0");
            code
        }
        tui::live::Ended::Code(code) => {
            drop(child);
            log::info("Tunnel closed", &[("exit", &code.to_string())]);
            println!("dry_run=0");
            code
        }
    }
}

// --- Main ---

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if matches!(arguments.first().map(String::as_str), Some("-h" | "--help" | "help")) {
        println!("{}", help());
        exit(0);
    }
    let args = parse(&arguments);
    let code = match args.command.as_str() {
        "paint" => paint(&args),
        "preview" => preview(&args),
        _ => open(&args),
    };
    exit(code);
}
