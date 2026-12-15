//! The golden frames: `tunnel paint` at fixed sizes and phases, both modes, both kinds of
//! target, compared with tests/frames/*.txt. TUNNEL_UPDATE_FRAMES=1 rewrites them instead
//! (`bin/tunnel-dev test --update`); the diff is the review.

use std::path::PathBuf;
use std::process::Command;

const SIZES: [(usize, usize); 4] = [(120, 40), (80, 24), (50, 16), (38, 9)];
const PHASES: [u64; 3] = [0, 7, 30];

fn paint(mode: &str, target: &str, width: usize, height: usize, phase: u64, extra: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_tunnel"))
        .args([
            "paint",
            "--mode",
            mode,
            "--local-port",
            "8080",
            "--remote-port",
            "3000",
            "--host-name",
            "server",
            "--here",
            "laptop",
            "--ssh-host",
            "user@example.invalid",
        ])
        .args(["--target", target, "--width", &width.to_string(), "--height", &height.to_string(), "--phase", &phase.to_string()])
        .args(extra)
        .output()
        .expect("tunnel paint runs");
    assert!(out.status.success(), "tunnel paint failed: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).expect("utf-8")
}

/// Compares, or rewrites under TUNNEL_UPDATE_FRAMES; returns the name on a mismatch.
fn compare(name: &str, actual: &str) -> Option<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/frames").join(name);
    if std::env::var_os("TUNNEL_UPDATE_FRAMES").is_some() {
        std::fs::write(&path, actual).expect("write a golden frame");
        return None;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    if expected == actual {
        None
    } else {
        eprintln!("--- {name} differs; expected:\n{expected}\n--- actual:\n{actual}");
        Some(name.to_string())
    }
}

#[test]
fn golden_frames() {
    let mut failed = Vec::new();
    for mode in ["L", "R"] {
        for (kind, target) in [("localhost", "localhost"), ("remote", "10.0.0.5")] {
            for (w, h) in SIZES {
                for phase in PHASES {
                    let name = format!("{mode}-{kind}-{w}x{h}-p{phase}.txt");
                    let frame = paint(mode, target, w, h, phase, &[]);
                    for (i, line) in frame.lines().enumerate() {
                        assert!(line.chars().count() <= w, "{name} line {i} is wider than {w}");
                        assert!(!line.contains('\x1b'), "{name} has an escape off a terminal");
                    }
                    assert!(frame.lines().count() <= h, "{name} is taller than {h}");
                    failed.extend(compare(&name, &frame));
                }
            }
        }
    }
    // The colors, pinned once: a frame with the copy flashing and the clipboard holding it.
    let ansi = paint("L", "10.0.0.5", 120, 40, 7, &["--color", "--clipboard", "--flash"]);
    failed.extend(compare("L-remote-120x40-p7.ansi.txt", &ansi));
    assert!(failed.is_empty(), "golden frames differ: {failed:?} (bin/tunnel-dev test --update rewrites them)");
}

/// The README's screenshots: `tunnel paint --svg`, rewritten by `bin/tunnel-dev screenshots`.
#[test]
fn screenshots_are_current() {
    let shots: [(&str, &str, &str, usize, usize); 4] = [
        ("L-localhost", "L", "localhost", 120, 36),
        ("R-localhost", "R", "localhost", 120, 36),
        ("L-remote", "L", "10.0.0.5", 120, 36),
        ("R-remote-stacked", "R", "10.0.0.5", 66, 40),
    ];
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/screenshots");
    let update = std::env::var_os("TUNNEL_UPDATE_FRAMES").is_some() || std::env::var_os("TUNNEL_UPDATE_SCREENSHOTS").is_some();
    let mut stale = Vec::new();
    for (name, mode, target, w, h) in shots {
        let svg = paint(mode, target, w, h, 20, &["--svg"]);
        let path = dir.join(format!("{name}.svg"));
        if update {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, &svg).unwrap();
        } else if std::fs::read_to_string(&path).unwrap_or_default() != svg {
            stale.push(name);
        }
    }
    assert!(stale.is_empty(), "screenshots are stale: {stale:?} (bin/tunnel-dev screenshots rewrites them)");
}

#[test]
fn colors_are_only_256_color_sgr() {
    let ansi = paint("R", "localhost", 100, 30, 3, &["--color"]);
    let mut rest = ansi.as_str();
    while let Some(at) = rest.find('\x1b') {
        rest = &rest[at + 1..];
        let end = rest.find('m').expect("an SGR ends in m");
        let codes = &rest[1..end];
        assert!(rest.starts_with('['), "only CSI sequences");
        for code in codes.split(';') {
            assert!(code.chars().all(|c| c.is_ascii_digit()), "SGR code {code}");
        }
        assert!(!codes.contains("38;2"), "no 24-bit color");
        rest = &rest[end + 1..];
    }
}
