# efny-dock

EscapeFromNY's dock as a program of its own: package and binary
`efny-dock`, drawn with gpui 0.3 on Wayland. It is not started by hand.
The GNOME Shell extension's dock host
([extension/src/dock/](../../extension/src/dock/), from `host-shell.ts`)
starts it from `/usr/local/bin/efny-dock` while `dock-enabled` is on,
places its windows and serves it from the shell. The plans it was built by
are [docs/plans/dock-process.md](../../docs/plans/dock-process.md) and
[docs/plans/dock.md](../../docs/plans/dock.md); they also speak of a dock
drawn in the shell itself, which is gone.

## Host and program

The program draws: the dock with its magnification and bounce, its menus,
and its stacks (the fan and the grid). It knows nothing of apps, windows
or files. The host tells it what to show (config, screen, tiles, stack
pages, menus) and carries out what it asks (clicks, menu commands, items,
drops), checking each against what it last sent.

They talk in JSON lines over the program's stdin and stdout, described
once in [PROTOCOL.md](PROTOCOL.md): its version, every message both ways, the
handshake, the caps and rejections, the queues, the ping that finds a
hung program and the exit statuses; which settings each end follows is in
[PROTOCOL-SETTINGS.md](PROTOCOL-SETTINGS.md), which it points to.
`protocol-fixtures.jsonl` holds example lines that the Rust and the
TypeScript tests both decode and re-encode, so the two ends cannot drift
apart (DPR-4).

The program is a private Wayland client of the shell: an xdg toplevel for
the dock and grabbing xdg popups for its menus and stacks. Where they go,
and how they stay usable in the overview (the shell's grab, a layer of
the host's own above the overview), is the host's (`window-shell.ts`,
`overview-host.ts`).

## From the spike

The protocol replaces the spike's (`efny-dock-spike` e202b38), which used
`{screen}`, `{tiles}`, `{menu}`, `{stack}`, `{page}`, `{gap}`, `{close}`,
`{launched}` objects and `["click", key]`-style arrays. They map to `screen`, `tiles`, `menu`,
`stack` (with `view` and `display` lifted out of the page), `subfolder`,
`gap`, `close`, `launched`, and `click`, `drop-files` (was `open`),
`ask-menu` (`menu`), `command`, `open-item` (`item`), `enter-folder`
(`enter`), `show-folder` (`folder`), `show-apps` (`showApps`). Tile flags
became `kind`s, and the stack face a `Face`. Its argv `--magnified` is now
`config.magnification`, and `--hosted <width>` is `screen`. Its local
`quit-dock` command is gone.

## Code

| Module | What |
|---|---|
| `main.rs`, `cli.rs`, `exit.rs`, `log.rs` | the start, argv (`--version` only), exit statuses, the log |
| `protocol/` | the codec (PROTOCOL.md); the host has its own, held to the same fixtures |
| `link/` | the handshake, the reader thread, the page thread, the writer thread |
| `model/` | the dock's state: the host's messages and the pointer in, effects out |
| `geometry/` | layout and motion, ported from `extension/src/dock/` |
| `art/` | icons, stack faces, turned icons, label text, all bounded |
| `stack/` | an open fan or grid, without gpui's windows |
| `ui/` | the gpui layer: the dock window, menus (drawn and tracked by `crates/efnyui`, as the menu bar's are), stacks |

Only `ui/` touches gpui. The UI thread takes from a bounded inbox (16
messages) and puts into a bounded outbox (64, dropped and counted when
full); pictures and stack bodies are made off it. Nothing the host sends
can panic it or grow it without bound: lines, tiles, pages, names, icon
files (size, kind, SVG, `.svgz` inflation) and log lines all have caps.

`geometry/` is checked against the files in `golden/`, which were computed
by the shell's own dock before it went; nothing makes them now, so a change
that is meant is made there by hand too. The host has a few of the sizes as
well (`reach.ts`), and `extension/tests/dock-process-reach.test.ts` holds
those to `golden/constants.txt`.

## Running and debugging

The program needs the host's pipes and a Wayland display. Run alone it
prints its `hello` and waits for the host's, and only then looks for a
display; `efny-dock --version` prints `efny-dock <version>` and starts
nothing (the installer checks it).

Its log is stderr, which the host leaves to the shell's journal: quiet
unless something fails, and then once for anything that could repeat.
`EFNY_DOCK_DEBUG=1` (exactly `1`) in its environment, which is the
shell's, adds debug lines, among them when the first frame was drawn, and
its start step by step (`src/log/steps.rs`), each step once, in ms since
`main`. The font and the first tiles' pictures are found on threads of
their own beside gpui's start, so their lines may come before "starting
gpui" or after "gpui is running" (the pictures always before "opening the
window"; the font even after "the window is open"):

    start: wrote its hello at 0 ms
    start: heard the host's hello at 1 ms
    start: starting gpui at 2 ms
    start: gpui is running at 20 ms
    start: the first tiles have their pictures at 25 ms
    start: has config, screen and tiles: opening the window at 30 ms
    start: found the labels' font at 51 ms
    the labels' font is "Noto Sans", looked up in 50 ms
    start: the window is open at 400 ms

(times from a nested shell, the font's from a headless debug build).
Everything up to "opening the window", and the font, is the program's own
work; the wait for "the window is open" is gpui's first window (the GPU
device and surface) and the compositor. The fonts are looked up on a
thread of their own once the host's hello is in and there is a display
(the desktop's font setting, fontconfig, the system's fonts): no frame waits for them, only a stack
page's or view's first label if it comes before they are found. To read
them in a real session, put `EFNY_DOCK_DEBUG=1` in
`~/.config/environment.d/90-efny-dock-debug.conf`, log in again, and
match the lines in `journalctl --user -b -o short-monotonic` against the
shell's `[escapefromny] Enabled` and "GNOME Shell started"; remove the
file and log in again to undo.

No Tokio, on either Linux target (DP-3): `scripts/no-tokio.sh` checks this
crate for x86_64 and aarch64 with its shipped features (wgpu names Tokio
for wasm only).

## Tests

```sh
cargo test --locked -p efny-dock                       # unit tests and tests/process/
cargo clippy --locked -p efny-dock --all-targets -- -D warnings
```

`tests/process/` runs the built binary: exit statuses, stdin ending or
failing, a wrong hello, no display, the command line. A debug build is
large (gpui and wgpu with debug info); use a release build for anything
but tests. The host's own tests are the extension's (`just test` in
`extension/`, the `dock-*` files). Both together, in a headless GNOME Shell
with a real pointer, are part of the menu bar's nested test, which opens the
dock's menus and minimizes a window into it:

```sh
cargo build --release --locked -p efny-dock -p efny-menubar -p hauk
HOSTED=1 FULL=1 sh crates/menubar/tests/nested/run.sh
```

It needs EscapeFromNY installed and `npm ci` run in `extension/`.

## Installing

`install/install.sh` builds it in the same `cargo build --release
--locked` as snake and installs it to `/usr/local/bin/efny-dock`, the one
path the host knows (DPR-1); see
[install/README.md](../../install/README.md) (The desktop programs).

## Licences

[THIRD-PARTY.md](THIRD-PARTY.md) lists every crate the binary links, with
its licence and repository, the system libraries it links and loads, and
the command that regenerates it. Run that command whenever `Cargo.lock`
changes what the dock links.
