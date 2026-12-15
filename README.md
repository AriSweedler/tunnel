# tunnel

`tunnel` draws an ssh `-L` or `-R` tunnel as a slowly turning portal: a card with a brown
double border and a vortex of ascii strokes, the raw ssh command colored by a key, and the
machines the connection crosses with a pulse running along the tunnel. Stage 1: it draws;
it does not open tunnels yet.

```
tunnel preview --mode L --local-port 8080 --remote-port 3000 --host-name server --ssh-host user@example.invalid
tunnel paint   --mode R --local-port 8080 --remote-port 3000 --host-name server --target 10.0.0.5 --width 80 --height 24 --phase 7
tunnel open    --mode L --local-port 8080 --remote-port 3000 --host-name server   # prints the command, dry_run=1
```

In a preview, Enter, `c` or a click on the box copies the command, `k` toggles its colors, and
`q`, Esc or Ctrl-C ends it.

From a checkout, `bin/tunnel <args>` builds when a source changed and runs the working tree;
`bin/tunnel-dev build|test [--update]|check` builds, tests (unit tests and the golden frames
under `tests/frames`) and checks. `docs/SPEC.md` is the contract: colors, glyphs, timings,
layout. Rust with `libc` only; MIT.
