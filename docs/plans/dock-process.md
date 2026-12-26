# Plan: the dock as its own process

Status: approved (Brandon, 2026-12-21: bring the new dock into the monorepo and
run a full review cycle on it until it is solid)
Owner: Brandon Sneed
Base: `main` at 604d474
Source: the spike, `/home/tester/work/efny-dock-spike` at e202b38 (its README
records what was proven and measured)

## Objective

Bring the spike's dock into this repository as production code: a gpui program
that draws the dock, and a thin host in the extension that runs it as GNOME's
dock on stock Mutter. Brandon uses the spike daily, so it must not lose anything
the spike does, and must never take the shell down or leave it unusable.

## Decisions

- **DP-1 Two docks, one switch.** The in-shell dock stays, unchanged, and stays the
  default. A new key `dock-renderer` (`shell` or `process`, default `shell`) picks
  which one `dock-enabled` turns on, live, without a new login. Preferences get one
  row for it. The in-shell dock goes only once the new one has everything it has;
  that is another plan.
- **DP-2 No copies.** The host is TypeScript in `extension/src/dock-process/` and
  imports the dock's existing modules (`dock/`, `dock/stacks/`). The spike's
  `host@dockspike/shared/` is a build copy and does not come along. Where a module
  needs a seam to be shared, add it there; the in-shell dock must not change behaviour.
- **DP-3 The program** is `crates/dock`, package and binary `efny-dock`, in the root
  workspace with its lints and gate. gpui stays at 0.3 from crates.io. No Tokio on any
  target we ship. `wgpu` names it for wasm only, which the all-targets guard
  (`scripts/no-tokio.sh`) would report: check this one crate for our two Linux targets
  (x86_64, aarch64) with its shipped features, keep the guard as it is for every other
  crate, and extend its self-test.
- **DP-4 Falling back.** If the program is missing, does not speak the host's protocol
  version, or keeps dying, the in-shell dock takes over for the session and the
  reason is logged once. The user is never left without a dock. An upgraded binary
  beside an extension that has not been reloaded is the normal case after an install,
  so the version check is real, not decoration.
- **DP-5 Installing.** `install/install.sh` builds and installs the program with the
  extension and uninstalls it. The host finds it by one fixed path.
- **DP-6 Settings** the program honours, live: magnification, stacks and their keys,
  dock-animate-opening, dock-show-indicators, dock-show-apps-button, dock-show-recent,
  dock-icon-normalize-skip, dock-replaced-docks (as the in-shell dock). `dock-icon-size`
  is included if the ported geometry takes it as a parameter without a redesign;
  otherwise it is listed in Not yet. Preferences say which settings the new dock does
  not follow yet, while it is the one chosen.

## Not in this plan

Autohide, reordering and dragging off on the dock itself, side positions, blur, the
list view (opens as a grid), the open tile's chevron, minimize targets, the menu bar.
List them in the docs as Not yet; do not build them.

## Work items

- **W1 Port the program.** From the spike's `dock/`. Production quality: no debug
  prints on stdout or in the normal log, no panics on bad input or a lost display,
  errors that say what failed. Remove the frame counter, or make it an opt-in debug
  flag that does not count time with nothing to draw (the spike's counts pauses).
- **W2 The protocol.** One written description beside the code: JSON lines, both
  directions, versioned handshake, every message and who may send it when. Both ends
  reject what they do not know without dying. Bounded queues: a stalled program must
  not grow the shell's memory or block it. Decide with evidence whether a hung program
  (alive, not answering) needs detecting.
- **W3 Port the host.** From the spike's `host@dockspike/*.js`. Every signal, source,
  grab, actor, cancellable and child process is released on every path: disable while
  starting, in the overview, with a menu or stack open, mid-drag, on lock, on logout.
  No blocking I/O in the shell.
- **W4 The switch and fallback** (DP-1, DP-4), schema, preferences, coexistence with
  Ubuntu Dock as today, `dock-debug-overlay` left to the in-shell dock.
- **W5 Installer** (DP-5) with its tests and README.
- **W6 Tests.** Bring the spike's nested-shell checks (`probe@dockspike`, 61 lines,
  both layouts) into `extension/tests/headless/` in the style of the dock smoke that is
  there, with a small real client in place of `fakedock`. Reference numbers for the
  ported geometry come from the TypeScript at test time or from a checked generated
  file, so the two docks cannot drift apart unnoticed. Unit tests for all pure logic on
  both sides. The run fails on any JS error, any Gjs, Clutter, St or Mutter critical
  from this code, or a change in `/var/crash`.
- **W7 Known defects to settle**, each fixed with a test or closed with evidence:
  1. A click on a second stack is lost in the last ~20 ms of the first one's close. The
     press never reaches the program (`RACE=1` in the spike reproduces it). Key repeat
     was tested and ruled out.
  2. The "no drop" cursor can linger over the dock though the drop works.
  3. The first stack opened hitches for a frame or two (34 to 37 ms seen at 3840 wide,
     120 Hz).
  4. The first frame takes 2.6 to 2.7 s after login on devpc, 0.6 s in the nested shell.
     Find where it goes. Fix what is ours.
  5. GNOME Shell died at 17:32:14 on 2026-12-21, the same second a plain-window build
     of the dock disconnected. Not reproduced. The suspected cause, the rounded corners'
     early dispose, is fixed on this base (746bf47). Run the close-and-kill matrix (in
     every state: idle, launching, menu open, stack open, opening and closing, in the
     overview with the grab out, mid-drag) with rounded corners on, on this base.
- **W8 States nobody has tested:** monitors added, removed, reordered and rescaled with
  the dock, a menu and a stack open; lock and unlock; the overview's app grid page;
  file drags from an app that enter the overview; very large folders and app counts;
  long, empty, right-to-left and emoji names; missing and broken icons; an icon theme
  change; a missing font.
- **W9 Docs.** `docs/plans/dock.md` and the READMEs say there are two docks and how to
  switch; the architecture (host, program, overview grab, layer) is written down where
  the code is; third-party licences for what the binary links.

## Private shell API

DK-3 (public API only) holds but for `Main.overview._grab` (read, to step out of the
overview's grab) and the drag `_delegate`. Each use is named in one place, guarded so
that a GNOME version without it loses the dock in the overview and nothing else, and
tested for that case.

## Done when

1. Everything the spike does works through the switch, on one monitor and on two with
   an external primary at 125 %.
2. The in-shell dock's own tests pass unchanged, and choosing it is as before.
3. W7 and W8 are each settled, with evidence.
4. All gates green on the final head: `scripts/check.sh`, the extension's `test`,
   typecheck and build, both docks' headless suites, the fullscreen stress for rounded
   corners, the installer's tests. Failures that were there on the base are shown to be
   unchanged.
5. The review cycle ends as Brandon's workflow says it does.
6. A test list for Brandon's real session, shortest useful first, with the way back out.
