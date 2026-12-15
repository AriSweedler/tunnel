# tunnel

An ssh `-L` or `-R` tunnel drawn as a slowly turning portal: the raw ssh command colored by a key,
the machines the connection crosses, and a pulse running along the tunnel while it is open.
`tunnel open --execute` runs the ssh and closes it when the portal ends.

![-L to the remote host's localhost](docs/screenshots/L-localhost.svg)
![-R back to this machine](docs/screenshots/R-localhost.svg)
![-L through the remote host to a third machine](docs/screenshots/L-remote.svg)
![stacked, when the terminal is narrow](docs/screenshots/R-remote-stacked.svg)

## Install

```
nix shell nixpkgs#cargo nixpkgs#rustc --command cargo install --git https://github.com/AriSweedler/tunnel
```

Or from a checkout: `cargo build --release`, then `target/release/tunnel`. Rust, `libc` only.

## Use

```
tunnel preview --mode L --local-port 8080 --remote-port 3000 --host-name server
tunnel open    --mode L --local-port 8080 --remote-port 3000 --host-name server --ssh-host user@example.invalid
tunnel open    --mode L --local-port 8080 --remote-port 3000 --host-name server --ssh-host user@example.invalid --execute
```

`open` without `--execute` prints the command and `dry_run=1`; with it, ssh runs (with
`BatchMode=yes`) for as long as the portal does. In the portal: Enter, `c` or a click on the
command box copies the command; `k` toggles its colors; `q`, Esc or Ctrl-C ends it.

Colors, glyphs, timings and layout: [docs/SPEC.md](docs/SPEC.md). MIT.
