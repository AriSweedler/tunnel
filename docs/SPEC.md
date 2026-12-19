# tunnel: the spec

`tunnel` draws an ssh `-L` or `-R` tunnel as a turning portal: a card with a brown double
border and a vortex of ascii strokes, a box holding the summary and the raw ssh command, the
chain of machines the connection crosses, and a key. This file is the contract; `tests/` and
the unit tests check it.

The look was settled on a zsh prototype (`tunnel-diagram.zsh` in the ari-driving-remote skill);
`tunnel paint` reproduces its `--no-color --width W` print cell for cell at every width from 50
up, the packet aside (the prototype's print has none). **Differences from the prototype** lists
what does not match and why.

## Commands

| command | does |
|---|---|
| `tunnel paint …` | one frame to stdout and exit; colored on a terminal or with `--color`, plain otherwise |
| `tunnel preview …` | the live portal, full screen, a frame every 100 ms, with no ssh; needs a terminal on stdin and stdout |
| `tunnel open …` | a dry run: the grey `# run on <here>` comment, the one-line command, `dry_run=1`; opens nothing |
| `tunnel open … --execute` | opens the tunnel: ssh under the live portal for as long as both run; off a terminal, ssh in the foreground |
| `tunnel --help` | the usage, with every flag |

Every command takes the tunnel: `--mode L\|R`, `--local-port X`, `--remote-port Y`,
`--host-name NAME` (required), `--ssh-host USER@HOST` (default NAME), `--target HOST` (default
`localhost`), `--here NAME` (default the hostname up to its first dot).

`paint` also takes `--width W` (10-1000; default the terminal's, else 80), `--height H`
(1-1000), `--phase N`, `--clipboard`, `--flash`, `--color`, `--svg` (the frame as an SVG: a
`#1c1c1c` background, xterm's 256-color palette as hex, a monospace font stack, every run of
glyphs placed at its cells and stretched to their width, 8.4 × 17 px a cell; inverse cells as a
rect in the color behind the text); `paint` and `preview` take
`--plain-command`. Without `--height`, `paint` draws the card just tall enough and leaves the
footer out (a printed card); with it, the frame `preview` would draw on an H-row screen.

`open` takes `--execute` and `--dry-run` (below).

**Exit codes**: 0 done (a dry run included; `q`, Esc or Ctrl-C ending a preview or closing a
tunnel included); 1 ssh did not start, or exited 0 on its own; ssh's own code when it exits
non-zero on its own (255 for a taken port or a refused key); 2 a bad argument or a missing
prerequisite (the error is logged; a bad argument then prints the help to stderr); 143 and 129
a portal ended by SIGTERM or SIGHUP.

## The command

```
ssh -N -o ExitOnForwardFailure=yes -o ServerAliveInterval=30 -L 127.0.0.1:X:TARGET:Y USER@HOST
ssh -N -o ExitOnForwardFailure=yes -o ServerAliveInterval=30 -R 127.0.0.1:Y:TARGET:X USER@HOST
```

`Tunnel::command_words` is its one source: the printed command, the copy and the spawn. In the box it wraps at word boundaries with ` \` continuations, two-space indents after
the first line; `-o`, `-L` or `-R` stays with its value when the pair and 5 more cells fit the
line. A line still longer than the box's inside wraps as gum's does: at a space, a word longer
than the inside cut where the inside ends.

**Colored by the key** (new over the prototype; Ari asked for it): the listen port 27, the
target:port 208, the host 82, `-L`/`-R` 201; `ssh`, the other flags, the `-o` values, the bind
address and its colons white (15). The key colors are bold, white is not. The ` \` continuations
are the only grey (245) in the command (Ari: "No grey in the command except for the newline
backslashes"). `--plain-command`, or `k` in a preview, shows every word white. A copy shows the command lines
inverted for 5 frames (the comment line is not inverted).

## Colors

256-color foregrounds only (`38;5;N`), bold and inverse; never 24-bit color, never a
background.

| role | color | where |
|---|---|---|
| you: where ssh runs | 226 | ` · you` after this machine's title, always here: the ssh command runs here |
| clients | 196 | the clients box over the listening label, and its arrow |
| the port clients hit | 27 | the listening label; the summary's from-port; the command's listen port |
| the ssh tunnel | 201 | the tunnel, the spinner, `forwarding`, `──▶`; the command's `-L`/`-R` |
| here (this machine) | 45 | its box, title and name |
| host (remote host) | 82 | its box, title and name; the command's host |
| where it comes out | 208 | the answering label, a target's box; the command's target:port |
| notes | 245 | the comment, the key's title, the footer, the command's ` \` continuations |
| the pulse | 201 ×5, 207, 213, 219, 231, 219, 213, 207 | the tunnel's cells along the route |
| the packet | 231 `◆`, bold | rides the whole route, tunnel and hops |
| the box border | 137 | the info box |
| the card border | 52 52 58 94 94 94 130 136 137 136 130 94 94 94 58 52 | 3 cells a color, clockwise |
| the vortex | 52 52 94 94 94 130 130 136 137 173 137 130 94 | along a lit arm, trailing to leading |

The key lists the first eight, in that order, in 1 to 4 columns as the width allows; no white
and no packet entry.

## Layout

- **Card.** At least 40 × 10 (`MIN_FRAME_W`, `MIN_FRAME_H`); smaller, the diagram is drawn bare.
  The border is `╔═╗║╚═╝`; the diagram is laid out for the card's width less 4 and centered in
  it (left margin at least 1, top margin at least 0; a diagram taller than the card is cut at
  the bottom). The footer is centered in the bottom edge.
- **Vortex.** Behind the diagram, inside the border: an oval clear middle whose half-axes are
  the card's half-width less 18 % of the width and half-height less 18 % of the height; outside
  it each cell's place along a 3-armed spiral (36 states, spacing 7, rows counted twice) picks
  whether it is lit (13 of 36 states) and its color, and the spin's tangent, bent 0.35 rad
  inward, picks its stroke `- \ | /`. The diagram's rows cover their own width.
- **Info box.** First, as wide as the diagram (side by side) or the whole width (stacked):
  `╭─╮ │ ╰─╯` in 137, one blank column of padding each side. Inside: the summary, a blank line,
  the comment cut to fit with `…`, the command. The summary is `forwarding localhost:X on HERE
  ──▶ TARGET:Y from HOST` (for `-R` the host listens and here answers) when it fits, else
  `HERE:X ──▶ HOST:Y` (a `localhost:` dropped). With a third machine as the target, the far
  end of ssh is a hop: `forwarding localhost:X on HERE ──▶ through HOST ──▶ TARGET:Y` when it
  fits, else `HERE:X ──▶ HOST ──▶ TARGET:Y`.
- **The chain.** Here's title is `HERE · you` (the name in 45, ` · you` in 226); the other
  titles are `HOST · remote host` and `TARGET · target`. -L: here (listens, holds "clients") ═
  host; with a target other than `localhost`, `127.0.0.1` or `::1`, a third box: here ═ host
  (`sshd`) ─ target. -R: here ═ host (listens, holds "clients"); with a target: target ─ here
  (`ssh`) ═ host. `═` is the tunnel, `─` a machine's
  own connection onward, in that machine's color.
- **Side by side** when each box's inside, `(width − gaps − 2n) / n` capped at 32, holds the
  longest title and the longest label plus 6; gaps are 10 beside the tunnel, 8 beside a hop.
  Titles centered over their boxes, labels centered in them, "clients" above its label with `▼`,
  the one route row through the labels with `▶` or `◀` at its head, the spinner under the
  tunnel's gap.
- **Stacked** otherwise: boxes 32 wide inside (or the width less 2, or the longest), the route
  down the column through every label's middle (`║` tunnel, `│` hop, `▼`/`▲` heads), each next
  box's title on the connector's last row, the spinner beside the tunnel, the whole centered;
  -R draws "clients" below its label with `▲`.
- **Every row** is cut to the screen's width, and a frame has no more rows than the screen.

## Timing

| what | rule |
|---|---|
| frame | 100 ms; the phase counts frames from 0 |
| card border and vortex | turn one step a frame (`PORTAL_SLOWDOWN` 1) |
| spinner `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏` | one step every 3 frames: the swirl turns 3× as fast |
| pulse | moves one cell a frame along the route in the flow's direction (-L away from here, -R toward it) |
| packet | 2/3 of a cell a frame from the route's start (-L the first cell, -R the last) to its end, then 2 frames' pause; a trip is ⌈3·len/2⌉ + 2 frames |
| copy flash | 5 frames inverted |
| clipboard check | `pbpaste` every 10 frames |

## The live portal

Raw input (no canonical mode, no echo; ISIG kept, so Ctrl-C is SIGINT), alternate screen, no
cursor, SGR mouse reports (`?1000h ?1006h`). Each frame is one write: home, each row cleared to
its end, then clear below; a size change clears the screen first. SIGINT, SIGTERM, SIGHUP and
SIGWINCH reach the loop through a self-pipe. `q`, a lone Esc (nothing more within 20 ms) and
Ctrl-C end it at once; Drop guards leave the alternate screen, turn mouse reporting off, show
the cursor and restore the terminal's modes on every way out.

Enter, `c`, or a left click on any of the info box's rows copies the one-line command:
`pbcopy` if on PATH, else `tmux load-buffer -w -` inside tmux, else OSC 52 to the terminal. The
footer then reads `✓ command in clipboard · …`, and otherwise `⏎ or click: copy the command ·
…`, where `…` is `q or Ctrl-C ends the preview` or, with a tunnel open, `q or Ctrl-C closes the
tunnel`. Taking the mouse is a
deliberate exception to /ari-tui-dashboard's no-mouse rule: Ari settled click-to-copy.

## The tunnel's ssh

`open --execute` checks ssh is on PATH, then runs the printed command with `-o BatchMode=yes`
after `ssh` (a key or agent is needed; a password prompt fails at once rather than hide behind
the portal). On a terminal: ssh in its own process group (so a Ctrl-C at the terminal reaches
tunnel, which closes ssh, and not ssh first), stdin null, stdout discarded, stderr kept; the
portal runs and checks ssh every frame. When the portal ends by `q`, Esc, Ctrl-C, SIGTERM or
SIGHUP, ssh gets SIGTERM, then SIGKILL after 0.5 s, and is reaped: a guard's Drop does it, so
a return or a panic's unwind does it too. When ssh exits on its own (`ExitOnForwardFailure` on a
taken port, a refused key), the portal ends, ssh's exit code is logged and its stderr follows
one `[ERROR] | line` per line, and tunnel exits non-zero. Either way, once the screen is left,
the grey comment and the command are printed again so they stay in scrollback, then
`dry_run=0`. Off a terminal: the comment and command first, then ssh in the foreground with
our stderr, until it exits or a signal ends tunnel (which ends ssh).

## Processes

`std::process::Command` appears only in `src/clipboard.rs` and `src/ssh.rs`;
`bin/tunnel-dev check` greps for it. A child gets an argv, never a shell string; it is capped
at 2 s (killed past that); its stderr is captured, and a failure is reported as
`cmd='…' reason='rc=N stderr=<first line>'`.

## Conventions from /ari-skill-shellscripts and /ari-skill-pythonscripts

Applied:

- **Logs** on stderr as `[LEVEL] message | key='value'`, values never in the message, colored
  only when stderr is a terminal and `NO_COLOR` is unset (`src/log.rs`).
- **Errors name the bad value and the constraint** (`[ERROR] not a port | flag='--local-port'
  value='0' valid='1-65535'`).
- **`-h`/`--help`**, with colored section headers on a terminal and an `Output:` section; an
  unknown flag or command logs the error, then prints the help to stderr, exit 2.
- **Parse, then validate, then run**; constants, then helpers, then the commands, then `main`.
- **Prerequisites up front**, all named at once: `preview` names whichever of stdin and stdout
  is not a terminal. Programs are looked up on PATH by reading it, never by `which`.
- **The mutation gate.** `open` is a dry run unless `--execute` is on its command line;
  `--dry-run`, or an inherited `DRY_RUN` other than empty or `0`, wins over `--execute` with a
  WARN; a dry run logs `would run | cmd='…'` and still runs every check.
- **`key=value` results on stdout**: `open` ends with `dry_run=1`, or `dry_run=0` once an
  `--execute` has opened (and closed) the tunnel.
- **Subprocesses**: argv lists, a wall-clock cap, stderr captured and logged on failure.

Set aside, and why:

- **The frame on stdout is not `key=value`.** `paint`'s product is a picture; a frame is its
  data. `open` keeps its comment and command lines above `dry_run=1` because a person copies
  them (the bead's contract).
- **No log line while the portal is up.** A log written under the alternate screen would tear
  the frame; a clipboard program's failure is kept and logged once the screen is left.
- **No shared lib to source** (`logging.zsh`, `skill_log.py`): a Rust binary built by Nix
  cannot source them; `src/log.rs` writes the same format.
- **No `$HOME/.claude/skills/...` invocation form or zsh entrypoint**: `tunnel` is a binary on
  PATH; `bin/tunnel` is the dev wrapper.
- **No branch-per-function with a log line on each path**: the renderer is a pure function
  called ten times a second; logging its choices would flood stderr and cannot reach the screen.

## Tests

`bin/tunnel-dev test` (and `check`, and the pre-commit hook):

- **Unit tests** (`cargo test`): the argv for -L, -R and a remote target; a flag kept with its
  value; the command's colors; the box exactly its width; a flash inverting only the command;
  gum's wrap; no row wider or taller than the screen at many sizes; the pulse one cell a frame
  with the flow; the packet's 2/3 speed and pause; the spinner at a third of the swirl; three
  boxes for a remote target; the footer; key and click parsing; a child's failure record.
- **Golden frames** (`tests/frames.rs`): `tunnel paint` at 120x40 (side by side), 80x24, 50x16
  (stacked) and 38x9 (bare), phases 0, 7 and 30, both modes, `localhost` and `10.0.0.5`, plain,
  as `tests/frames/<mode>-<localhost|remote>-<W>x<H>-p<phase>.txt`; and
  `L-remote-120x40-p7.ansi.txt`, colored, with the clipboard and flash on, pinning the SGR. Each
  plain frame is also checked for no row over W, no more than H rows and no escape byte.
  `bin/tunnel-dev test --update` rewrites them; the diff is the review.
- **Exit codes**: bad mode, ports 0 and 70000, an unknown flag or command and `preview` off a
  terminal all exit 2.
- **`open --execute`** (`tests/open.rs`, off a terminal, with `tests/stubs/ssh` first on PATH:
  it records its argv and pid, then sleeps, or with `STUB_MODE=fail` exits 255 as a taken port
  does): the argv for -L and -R exact, BatchMode included; SIGTERM, SIGHUP and SIGINT leave no
  stub ssh alive and print `dry_run=0`; a failing ssh's code (255) and stderr reach ours; a
  `DRY_RUN=1` run starts no ssh.
- **The portal**, by hand in a private tmux server (`tmux -L <name>`) with the stub ssh and
  stub `pbcopy`/`pbpaste` first on PATH: rows never wider or taller than the pane at 100x30 and
  after a resize to 80x24; Enter and a click on the box copy; `q`, Esc, Ctrl-C, `kill -TERM`
  and `kill -HUP` leave no stub ssh and the terminal restored (icanon, echo, no alternate
  screen, no mouse reporting); a failing stub ssh leaves the screen and exits 255 with its
  stderr logged.
- **Screenshots** (`tests/frames.rs`): `docs/screenshots/*.svg` are `tunnel paint --svg` at
  phase 20 (the packet shows): -L and -R to `localhost` and -L to `10.0.0.5` at 120x36, side by
  side, and -R to `10.0.0.5` at 66x40, stacked. A stale one fails the tests;
  `bin/tunnel-dev screenshots` rewrites them; the diff is the review.
- **CI** (`.github/workflows/ci.yml`), on every push and pull request, on Linux and macOS:
  `cargo fmt --check`, clippy with warnings as errors, `cargo test`, `bin/tunnel-dev check`.
  Nothing needs a clipboard program; the ssh tests use the stub.
- **`check`** adds the dry run's output, the subprocess grep, the leak grep of tracked files
  against `~/.local/share/tunnel/denylist.txt` and the commit identity.

## Differences from the prototype

- **No row is wider than the screen.** Where the prototype's diagram overflows its width (40
  columns framed; under 40 bare, where a stacked box's title rides past the edge) the rows are
  cut at the width.
- **A card needs 40 columns.** The prototype's live mode framed any width once the height was
  10 or more (a precedence slip in `card()`); here a screen under 40 × 10 draws the diagram bare.
- **The packet shows at every phase**, `paint` included; the prototype's static print has none,
  and its live mode drew none on the first frame (the route's length came from the frame
  before). Here the route is measured first, so a frame depends on its phase alone.
- **Exit codes.** Ctrl-C ends a preview with 0 (the prototype: 130); SIGTERM 143, SIGHUP 129 as
  before.
- **The command is colored** by the key; `k` toggles it in a preview.
- **The clipboard program is capped at 2 s**, and its failure falls through to the next way to
  copy, logged after the preview ends.
- Kept as the prototype has them: a footer wider than the card (under ~62 columns) covers the bottom edge's
  corners; a stacked diagram taller than the card is cut at the bottom (80x24 with three boxes).
