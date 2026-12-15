---
name: ari-dotfile--submodule-tunnel
description: Work on `tunnel`, the Rust CLI that draws an ssh -L/-R tunnel as a turning portal (a brown card with a vortex, the ssh command colored by a key, the chain of machines, a pulse and a packet) and, with `open --execute`, runs that ssh for as long as the portal does. Use when editing the renderer, the golden frames or the screenshots, the live portal, the ssh child or the clipboard, or the repo's CI; docs/SPEC.md is its contract. The repo is a dotfiles dev repo, a plain clone at ~/dotfiles/.config/tunnel (linked to ~/.config/tunnel) that the shared Nix flake reads as an input. To open a tunnel to one of Ari's hosts, use ari-driving-remote's bin/tunnel.zsh (§ Open a tunnel), not this skill. Commits, pushes and the flake.lock bump follow ari-dotfile--submodule.
---

# tunnel in the dotfiles

`tunnel` is one Rust crate, `libc` its only dependency. `tunnel paint` prints one frame,
`tunnel preview` runs the live portal with no ssh, `tunnel open` prints the ssh command as a
dry run and with `--execute` runs it under the portal. The look was settled on a zsh prototype
and is now pinned by golden frames; `docs/SPEC.md` is the contract (colors, glyphs, timings,
layout, the ssh child, exit codes). `/ari-dotfile--submodule` has what every dev repo shares:
the layout, `main`, commits, the user's push and lock bump, the generic failures. This skill has
what is tunnel-specific.

Opening a tunnel to a host definition is `ari-driving-remote`'s `bin/tunnel.zsh`: it resolves
the definition's `host=` and this machine's name and execs `tunnel open`.

## Layout

| Piece | Path |
|---|---|
| Checkout (public) | `~/dotfiles/.config/tunnel`, upstream `github.com/AriSweedler/tunnel`; the shared flake wires the input, package and skill link |
| Dev wrapper | `bin/tunnel`: builds when `Cargo.toml`, `Cargo.lock` or a `src/**/*.rs` is newer than the binary, then `exec`s it; the build lives under `$XDG_CACHE_HOME/tunnel/target` |
| Dev driver | `bin/tunnel-dev build\|test [--update]\|check\|screenshots` |
| Arguments, commands | `src/main.rs` (parse, validate, the dry-run gate, paint, preview, open); `src/log.rs` (`[LEVEL] message \| key='value'` on stderr) |
| Model | `src/model.rs`: `Tunnel`, `command_words` (the one source of the printed command, the copy and the spawn) |
| Renderer (pure) | `src/render/`: `mod.rs` (`render(&Tunnel, &View) -> Frame`, the palette), `cell.rs`, `card.rs` (border, vortex), `info_box.rs` (summary, command, gum's wrap), `diagram.rs` (the chain, wide or stacked, pulse, packet, key), `svg.rs` (`paint --svg`) |
| Live portal | `src/tui/terminal.rs` (raw mode, alternate screen, mouse, signal pipe), `src/tui/live.rs` (the 100 ms loop, keys, clicks) |
| Processes | `src/ssh.rs` (the ssh child and its Drop guard), `src/clipboard.rs` (pbcopy, tmux, OSC 52; bounded children) |
| Tests | unit tests in each module; `tests/frames.rs` (golden frames under `tests/frames/`, screenshots under `docs/screenshots/`); `tests/open.rs` with `tests/stubs/ssh` |
| CI | `.github/workflows/ci.yml`: fmt, clippy, test, `tunnel-dev check` on Linux and macOS, actions pinned to SHAs |
| Hooks | `.githooks/pre-commit` (`tunnel-dev check`), `.githooks/commit-msg` (denylist grep); `core.hooksPath=.githooks` is local config |
| Denylist | `~/.local/share/tunnel/denylist.txt` (local tier; absent → the leak greps are skipped) |
| This skill | `skills/ari-dotfile--submodule-tunnel/SKILL.md` |

## Commands

| command | does |
|---|---|
| `~/.config/tunnel/bin/tunnel paint --mode L --local-port 8080 --remote-port 3000 --host-name server --width 120 --height 36 --phase 20` | one frame from the working tree; `--color`, `--svg`, `--clipboard`, `--flash`, `--plain-command` as the spec says |
| `~/.config/tunnel/bin/tunnel preview …` | the live portal, no ssh; Enter/`c`/click copies, `k` toggles colors, `q`/Esc/Ctrl-C ends |
| `~/.config/tunnel/bin/tunnel open … [--execute]` | the dry run, or the tunnel under the portal |
| `tunnel-dev build` | `cargo clippy -D warnings` and `cargo build --release --locked`; cargo from PATH, else `nix shell nixpkgs#cargo …` for the run |
| `tunnel-dev test` | build, `cargo test` (unit tests, golden frames, screenshots, the stub-ssh tests), the exit-code cases |
| `tunnel-dev test --update` | rewrites the golden frames from the current build |
| `tunnel-dev screenshots` | rewrites `docs/screenshots/*.svg` from `tunnel paint --svg` |
| `tunnel-dev check` | `cargo fmt --check`, build, test, open's dry run, the subprocess grep, the leak grep, the commit identity; ends in one `[OK]` line |

## Rules

- **The spec is the contract.** A change to what a frame shows, a color, a glyph, a timing, a
  key, an exit code or the ssh child changes `docs/SPEC.md` in the same commit.
- **The renderer is pure.** Nothing under `src/render/` reads the clock, the terminal or the
  environment; a frame is a function of the tunnel, the size, the phase, the clipboard flag, the
  flash and the command style. The loop in `src/tui/live.rs` decides those.
- **A changed frame is a diff, reviewed on purpose.** After `tunnel-dev test --update` or
  `tunnel-dev screenshots`, read `git -C ~/.config/tunnel diff -- tests/frames docs/screenshots`
  before committing: every changed cell must be one the change meant; else
  `git -C ~/.config/tunnel checkout -- tests/frames docs/screenshots` and fix the code. A stale
  frame or screenshot fails the tests and CI.
- **`libc` is the only dependency.** No crossterm, ratatui or a regex crate: the look is
  cell-exact plain ANSI. `Cargo.lock` is committed and changes with `Cargo.toml`.
- **Processes only in `src/ssh.rs` and `src/clipboard.rs`** (`tunnel-dev check` greps): an argv,
  never a shell string; a wall-clock cap or a guard whose Drop kills and reaps; stderr captured
  and logged on failure, and never while the alternate screen is up.
- **Sample values only: the repo is public.** Machines are `laptop` and `server`, the target
  `10.0.0.5`, the ssh host `user@example.invalid`: no real hostname, domain, email or username in
  code, tests, docs or screenshots. When `check` logs `leak grep skipped: no denylist`, read the
  staged diff and the message for them yourself.
- **Clippy and rustfmt are fixed in the code.** NEVER drop `-D warnings`, NEVER add
  `#[allow(...)]`; `rustfmt.toml` sets the width.
- **Linux before a commit that touches `src/`, `tests/` or `Cargo.*`**, as CI will: the
  container recipe in `/ari-dotfile--submodule-plugged` § Rules with `--platform linux/arm64`
  on an Apple-silicon Mac (amd64 under QEMU segfaults the linker), `zsh` and `openssh-client`
  installed, then `cargo fmt --check`, clippy, `cargo test` and `zsh bin/tunnel-dev check`.
- **The live portal is tested in a private tmux server** (`tmux -L <name>`, never Ari's), per
  `/ari-tui-dashboard` § Test recipe, with `tests/stubs/ssh` and stub `pbcopy`/`pbpaste` first
  on PATH, never Ari's clipboard or a real host: rows within the pane at 100x30 and after a
  resize to 80x24; `q`, Esc, Ctrl-C, `kill -TERM`, `kill -HUP` leave no stub ssh and the terminal
  restored. A real tunnel is opened only on Ari's word.
- **Commits, pushes and the lock bump** follow `/ari-dotfile--submodule`: identity and hooks
  first, commit on `main`, explicit paths, `tunnel-dev check` must end `[OK]`, NEVER
  `--no-verify`, NEVER push (Ari's `dotfiles push` pushes and bumps `flake.lock`).

## When it fails

| symptom | cause | do |
|---|---|---|
| `golden frames differ: [...]` | a renderer change moved cells | meant → `tunnel-dev test --update`, read the diff; else fix the code |
| `screenshots are stale: [...]` | the frame changed under a screenshot | `tunnel-dev screenshots`, read the diff |
| `cargo fmt --check failed` | unformatted code | `cargo fmt` (or `nix shell nixpkgs#cargo nixpkgs#rustfmt --command cargo fmt`) |
| `a process started outside clipboard.rs and ssh.rs` | a `Command` elsewhere | move it into one of the two, or do it without a process |
| `open --execute` ends at once with `rc='255'` | ssh refused the key (BatchMode) or the port is taken (`ExitOnForwardFailure`); its stderr follows the line | Ari accepts the host key and loads his key once; pick a free port |
| the terminal is left odd after a test | the process was SIGKILLed (no Drop ran) | kill the private tmux server; `reset` in Ari's terminal is his |
