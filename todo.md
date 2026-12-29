# Escape from New York — TODO

## Current State

Working macOS/Unity-style global menu bar for GNOME Shell with:
- Rust daemon handling GMenuModel and dbusmenu protocols
- GNOME Shell extension rendering menus in the top panel
- Hover-to-switch between open menus via PointerWatcher
- App name menu with window actions (Minimize, Maximize, Always on Top,
  workspace/monitor switching, Hide/Show All, Quit)
- Normalized app name display (strips reverse-DNS, title-cases)
- Default File/Edit/View menus for apps with no exported menus
  (fires keybindings via sendAccelerator using Clutter.KEY_* constants)
- Toggle states (checkmarks/radio) for both protocols
- Live enabled/toggle state updates via org.gtk.Actions.Changed
- Dbusmenu ItemsPropertiesUpdated + LayoutUpdated signal handling
- Dbusmenu visible property filtering
- Debounced MenusChanged with deduplicated layout watch subscriptions
- GSettings prefs for font, font size, and item spacing
- Full dbusmenu tree pre-fetching for instant submenu display
- Accel-based activation fallback for items without working GActions
- Retry timer for late dbusmenu registrations (with proper count tracking)
- Unity action routing to menubar path (from Fildem): `unity.*` items are activated
  there (gtk4-inject-r2 RB2-4), never described (F3), so their states are unknown

## High Priority

**Menu sources beyond exported menus**
Almost no app exports a menu on GNOME Wayland, so most apps fall back to
accel configs. Plan: [docs/plans/menu-sources.md](docs/plans/menu-sources.md)
(read menus from app resources, run actions through AT-SPI).

**Extension install**
The daemon has its install (daemon/install/install.sh, snake.service);
the extension still installs by hand.

**Untitled-menu rule 4: boolean toggle state unknown offline and at focus**
F2's state vote (stateful items vote View) sees a radio choice by its target
everywhere, but a boolean toggle only by its action's state: the harvest has
none (`.ui` gives no state, so `snake dump --placements` and step 4 give it no
vote), and a GMenu source has states only on menu open, so the Focus frame and
the Open frame can place a mixed section differently (gtk4-inject-r2 RB2-2;
`crates/snake/src/frame/votes.rs`). Options: describe the app's and window's
groups (DescribeAll states) at focus too, or take stateful hints offline from
the `.ui` or a GtkShortcut.

**A frozen menu bar after a suspend onto another screen**
Seen 2026-12-29: the lid was closed on the laptop's screen (the session locked,
which stops the menu bar's program) and the machine woke up docked. A still
image of the old bar, its clock at the moment of the suspend, stayed on top of
the new one, though its program was gone. Cause not found; `cover.ts` only
hides the shell's panel. Look at what becomes of the dead window's actor when
the shell stops drawing halfway through its close.

## Medium Priority

**More starter configs**
Ship configs for common no-menu apps (Firefox, Warp, VS Code, etc).
Community contributions welcome — it's just JSON.

**App icon in the menu bar**
Show the app icon next to the name like macOS does. Look up via Shell.App
from the app ID / wm_class.

## Big Picture

**libglobalmenu — developer library**
Rust crate (with C FFI) that any app can link against to register menus
with the daemon. Shell-agnostic, no GTK/Qt dependency. Wraps all the DBus
ceremony (com.canonical.dbusmenu, RegisterWindow, GetLayout, AboutToShow,
Event, etc.) into a clean builder API. Dev just declares their menu tree
and provides activation callbacks. The lib handles export, lazy population,
property updates, everything.

**Renderers for other desktop environments**
The daemon is already shell-agnostic — it speaks DBus and serves JSON.
Build thin renderer plugins for other environments:
- KDE/Plasma panel widget
- Hyprland/Sway (waybar module or standalone layer-shell bar)
- Cosmic (when panel plugin API stabilizes)
- Any X11 WM (standalone bar, similar to polybar/i3bar modules)

Each renderer is disposable and replaceable. The daemon + lib are the
platform. This is the whole point of the architecture.

**Rounded corners: Gjs-CRITICAL when a window closes in the overview**
`extension/src/roundedCorners/patch/add_shadow_in_overview.ts` (line 29
of the built `.js`): closing a window while the overview is open logs
"Clutter.Clone ... already disposed" — the preview's destroy handler
destroys a clone already destroyed with the preview. Found by the dock's
headless smoke (loop dock-r1, FIX-D2), which fails on any Gjs-CRITICAL, so
dock probes avoid closing windows in the overview until this is fixed.

### Dock (loop dock-r1 review leftovers; record in `docs/loops/dock-r1/`)

**GNOME Shell bug: dash TypeError on a new first favorite (R7-01, DK-17)**
GNOME Shell 50.1 `ui/dash.js:598-602` (`_adjustIconSize`) throws
`firstIcon.icon is null` when `favorite-apps` gains a new first entry while
the overview is hidden (the hidden dash makes a new `DashIcon` whose
`BaseIcon.icon` is null until styled). The moved app's dash icon stays at
scale 0, and `main.js:1078-1081` leaves the deferred-work timer stale (a
later `GLib-CRITICAL Source ID … not found`). Reproduces with the dock off;
the dock reaches it by dragging a tile to the first pinned place. Ubuntu
Dock's own dash calls `ensure_style()` on the BaseIcon
(`ubuntu-dock@ubuntu.com/dash.js:672`). Report upstream; no fix inside the
dock's public-API rule (review-d5.md §4).

**Dock: minimize key ignores height in tests (R7-02, nit)**
`src/dock/minimize-model.ts:39-41` `targetsKey`: a mutant dropping
`${r.height}` survives the node tests. No trigger (icons are square). Fix:
in the key test, change only one rect's height.

**Dock: gap redraw after a non-rebuild magnification change untested (R8-03, nit)**
`src/dock/view.ts:161` (and the defensive guard `magnification.ts:100`).
Fix: probe step toggling `dock-magnification` while a tile is held, check
`hidden && moved > 0` with no pointer motion.

**Dock: smoke log scan exempts blocks naming an Ubuntu Dock widget (R9-04, nit)**
`tests/headless/dock-smoke.sh` awk (`ud = ($0 ~ /ubuntu-dock_ubuntu_com/)`):
a critical naming an Ubuntu Dock widget is exempt even with our frame
innermost. Fix: decide by the first `file://` frame when there is one; use
the header name only for frameless blocks. Also: a plain
`console.error("text")` from our code has no stack and is flagged only if
its text names the extension.

**Dock: smoke runs Ubuntu Dock as a user extension, not the `ubuntu` mode's (R9-05, coverage)**
`tests/headless/dock-smoke.sh` keyfile. Brandon's session is mode `ubuntu`
(parent `user`), where Ubuntu Dock is a mode extension. Fix: run the
coexist phase with `--mode=ubuntu` if the headless shell supports it.

**Dock: post-disable restore may fire during the shell's version-validation reload (R9-06, nit)**
`src/dock/coexist.ts:297-308`: toggling `disable-extension-version-validation`
could flash Ubuntu Dock on and off once. Developer toggle; document near
`coexist.ts:150-154`.

**Dock: restore adds Ubuntu Dock to `enabled-extensions` where it was only a mode extension (R9-07, nit)**
`src/dock/coexist.ts:271`. No visible effect; document in DK-8.

**Dock: an old dock autostart copy stops counting as the dock's after the app file changes (R10-02, nit)**
`src/dock/autostart.ts:135` (exact equality with today's `autostartCopy`).
After an app update, unticking switches the old copy off in place instead of
removing it, and re-ticking re-enables the stale copy. Fix: record which
files the dock wrote, or rewrite from the current app file on re-tick when
only dock-written keys differ.

**Dock: a write during a snap refresh can drop a recent id for good (R10-03, nit)**
`src/dock/recent-watch.ts:70-77` with `lookup_app(id) !== null`. Fix: hide
uninstalled ids from the shown list only; prune the stored list only after
an `installed-changed` settle, or let the cap push them out.

**Dock: Open at Login round trip normalises line endings (R10-04, nit)**
`src/dock/autostart.ts:106`: CRLF comes back LF, and a final newline is
added. Fix: keep the separator and final-newline state, or document it.

**Dock: no node tests for D7's shell layers (R10-06, coverage)**
`src/dock/recent-watch.ts`, `src/dock/bounce-view.ts`. Fix: move the bounce
bookkeeping (id → clock/tile transitions) and `DockRecent.#write`'s decision
into pure modules with node tests.

**Dock: coexistence can leave no dock when ours is "on" but not running (X-B-02, minor, no trigger on the normal path)**
`src/dock/coexist.ts:215-217` (`#oursOn` reads the setting, not whether a
dock is built) and `:285-309`; `src/dock/index.ts:138-146`. Reached only if
`build()` throws, the extension errors in `enable()`, or it is disabled while
locked/INACTIVE. Fix: tell `DockCoexistence` whether a dock is running
(callback from `follow`) and restore when none is; document "turn the dock
off before disabling or removing the extension".

**Dock: fallback Empty Trash (no GVfs) can orphan items (X-B-03, nit)**
`src/dock/trash.ts:178-180`, `trash-model.ts:86`: `files` and `info` are
emptied independently. Fix: delete a `.trashinfo` only after its
`files/<name>` is gone.

**Dock: 120 Hz smoothness is logged, not asserted (X-A-04, observation)**
`tests/headless/dock-probe/magnify.js:147-149`. Headless runs showed 0-5
dropped frames on slow sweeps (handler ~170 µs); hardware smoothness is
Brandon's hands-on check.

**Dock: background and hover zone resized per magnification frame (X-A-05, observation)**
`src/dock/magnification.ts:280-295`. If hardware stutters, make the
background a fixed-size actor scaled along the main axis with end caps.

**Dock: on a full-edge dock the hovered icon is not the biggest (XS-01, minor; Brandon: keep as todo)**
`src/dock/magnify.ts:194-202`. Since 9eca5e6 (`keepInside`) the shift is added
after the warp, which is still centred on the pointer's rest position, so near
the ends of a dock that fills its edge (left/right ~21+ apps at 1080p, bottom
~40) the bump trails the pointer (hovered icon 0.86-0.99 of its neighbour).
Fix: solve `x' + shift(x') = x` (monotone, min slope 0.61-0.82; a few
allocation-free bisection/secant steps) and warp around `x'`; node test
"pointer on drawn icon j => argmax scale = j" for a full left dock.

**Dock: far end of a full side dock drawn over the top bar (XS-02, minor; Brandon: keep as todo)**
`src/dock/magnify.ts:27-34`. Nothing clips the chrome along the main axis
(`set_clip` only while hidden, `visibility.ts:255`); with the near end kept
flush the far end moves ~30 px further over the top bar (bottom dock: onto a
left neighbour monitor). The comment and 9eca5e6's message wrongly say it is
clipped. Fix: clip the chrome to the work area along the main axis while
magnified, or at least correct the comment.

**Dock: debug overlay ignores the keepInside shift (XS-03, nit)**
`src/dock/magnification.ts` `#apply` passes the rest `#x` to `overlay.frame`.
Pass `x'` and the shift (with the XS-01 fix).

**Dock: harness core-limit leftovers (REVIEW-XS/FIX-X nits)**
The justfile gjs recipes (`test-dbus`, window-buttons) are not wrapped in
`prlimit --core=1:1 --`, so a crash there reaches apport. A child lowering
RLIMIT_CORE to 0 would also reach apport (the kernel guard is `== 1`); say so
in the `dock-smoke.sh:64-73` comment. The smoke leaves
`$TMPDIR/node-compile-cache` behind; set `NODE_DISABLE_COMPILE_CACHE=1` in
its scrubbed env.

**Dock: Debugging group leftovers (V1-02, V1-03, loop dock-r2; nits)**
`schemas/...gschema.xml` `dock-debug-overlay` description: the part after
the semicolon has no verb ("…For tuning; set by the Debugging switch on the
Dock tab…"; keep "Debugging group" or update `tests/dock-settings.test.ts`).
`src/prefs-dock-debug.ts`: mutants deleting `group.add(row)` or dropping the
row's subtitle survive the source-regex tests; add matches for both in
`tests/dock-prefs-model.test.ts`.

**Dock: autohide leftovers (V2-02, V2-03, loop dock-r2; nit/coverage)**
Re-wrap `tests/headless/dock-probe/xdnd.js:6` and the justfile smoke comment
line. The `#replace` moved/not-moved split (`src/dock/visibility.ts`) is
headless-checked only for autohide on while hiding: add probe steps that
toggle autohide off during `hiding` (a slide-in must be seen) and change
`dock-position` during `hiding` (ends hidden on the new edge, one barrier).

**Dock: icon normalization leftovers (V3-01..V3-05, DK-27, loop dock-r2)**
- V3-01 (minor, consequence not established): `src/dock/drag.ts:146` makes
  the drag copy at the default 128 px texture and sizes it to the fitted
  actor, so for n > 1 (Claude 1.04, Zed 1.04, up to 1.2) the copy is either
  slightly small or upscaled. Make it at the tile icon's `icon_size`.
- V3-02 (minor [S], no trigger here): `src/dock/icon-fit-shell.ts` loads icon
  files synchronously on the compositor thread at every dock build (login,
  every unlock); an `Icon=` path on a stalled network/FUSE mount or a huge
  file would freeze the shell. Skip measuring (n = 1) for remote files or
  files over ~1 MiB; keep the fit cache at module level so unlock does not
  re-measure (~30 ms per unlock today).
- V3-03 / DK-27: one `St.IconTheme` lives for the shell's life (documented
  exception). Make it per dock and drop it in `destroy()` before any
  extensions.gnome.org submission.
- V3-04 (coverage): add `St.TextureCache.get_default()` to the probe's
  leak-check sources (`tests/headless/dock-probe/leaks.js`); node tests for
  `DockIconFit` (key composition, theme-change generation, skip list).
- V3-05 (nit, no trigger): measuring uses 128 × round(texturePx/128) while
  St draws at ceil(128n) × ceil(sf); measure at St's lookup scale.

**Dock: overview leftovers (V4-01..V4-04, DK-28, BUILD-LT02 observation, loop dock-r2)**
- V4-01 / DK-28 (minor, accepted): with GNOME's dash hidden, DK-17's
  TypeError (`dash.js:602`) fires at most once per shell lifetime when the
  dash's first item was never styled: Ubuntu Dock held the dash at shell
  start and ours took it first (the smoke's setup; possibly a login race),
  a new first favorite, or ours turned on in a session where Ubuntu Dock
  held the dash. If our dock is then switched off and no other dock takes
  over, GNOME's overview dash lacks those icons until the next login. No fix
  inside DK-3/DK-25; report upstream with R7-01.
- V4-02 (nit): `tests/headless/known-dash.awk` has no upper bound; fail the
  smoke when more than 1 (or 2) known dash errors are set aside.
- V4-04 (coverage): add `Main.extensionManager` to the leak probe's sources
  (`tests/headless/dock-probe/leaks.js`).
- Observation (pre-existing at 4f8081c, no user trigger): toggling the dock
  off/on and disabling/enabling the extension within one frame logs Clutter's
  "Spurious clutter_actor_allocate ... efny-dock which isn't a descendent of
  the stage".

**Dock: exit-review leftovers (V5-B-01..V5-B-04, loop dock-r2; nits/coverage)**
- V5-B-01: done on `tester/dock-show-apps` (5fc05e7, loop showapps-r1): the
  combo helpers moved to `src/prefs-dock-combo.ts`, `prefs-dock.ts` 228
  lines. (The smoke's half, with V4-03, was fixed in 2255caf.)
- V5-B-02 (nit): `src/dock/icon-fit-shell.ts:117-118` resets the shared
  theme's search path once per live `DockIconFit` (idempotent); say so in a
  comment.
- V5-B-03 (coverage): no node test makes `FitCache.get`'s `measure()` throw
  (`src/dock/icon-fit.ts:166-171`); assert one call over two `get`s and a
  null result.
- V5-B-04 (coverage): `tests/headless/dock-probe/icon-fit.js` checks bottom
  and left only; add a right-position rest/magnified pair.

**Dock: FIX-V5 re-review leftovers (V6-01..V6-03, loop dock-r2; nits/coverage)**
- V6-01 (nit, read from code, not run): closing the overview with the
  touchpad swipe leaves `animationInProgress` false, so Show Apps clicked
  before the swipe's end animation finishes is treated as closed and the
  shell reopens on the window picker. In `src/dock/overview-shell.ts:77`
  treat `!visibleTarget && visible` as closing (`visible` is public).
- V6-02 (coverage): the `Main.overview.hide()` wiring in
  `src/dock/menu-commands.ts:162` is untested for `show-in-files` and
  `open-trash` (an `open-trash` `break` -> `return` survives); add a probe
  step that runs Trash Open in the overview.
- V6-03 (coverage): `DockOverviewDash.destroy()` -> `cancelAppGridAfterClose()`
  (`src/dock/overview-shell.ts:160`) is untested; add a probe step that
  switches the dock off during the close after a Show Apps click.

**Dock: Show Apps switch leftovers (loop showapps-r1; record in `docs/loops/showapps-r1/`)**
- S1-03 (coverage): `tests/headless/dock-probe/show-apps.js:149-166`
  `toggleMidDrag` records `moved > 0` and then re-aims the pointer, so the
  frame right after a mid-drag rebuild is not checked. Record the gap index
  right after the toggle and compare it with the target for the unchanged
  pointer.
- Pre-existing (BUILD-SA01 note; REVIEW-SA01: not newly reachable, not
  worse): after a rebuild that changes the dock's length mid-drag (an app
  starting or quitting, the recent list changing), `src/dock/drag.ts` draws
  the gap from the stale dock-relative `session.at` until the next pointer
  motion; a release with no motion in between drops one slot off the drawn
  gap. Fix: on `slotsMade` during a drag, recompute `at` from the pointer's
  stage position against the new layout before `#show`.
- DK-37 follow-up (only if Brandon wants it): with the Show Apps tile off
  there is no pointer route to the app grid (GNOME's dash is hidden by
  DK-25). Cheapest within DK-3: a "Show Apps" entry in the dock's menu.
  Super+A, Super twice and the gesture still work.
- DK-37 evidence gap: only Super+A and `Main.overview.showApps()` are
  exercised headless; Super twice, Super+Alt+Up and the swipe are from code
  reading.
- S2-01 (coverage): the live smoke never drags an unpinned app with the
  tile off and no favorites (DK-38's pin-to-first-slot and own-slot rule are
  node-tested only, `tests/dock-show-apps-layout.test.ts:149-233`). Add a
  probe step with no favorites and two probe windows: drag the second onto
  the first slot (pinned at 0), drag the first onto itself (favorites
  unchanged).
- S2-02 (nit): `tests/headless/dock-probe/show-apps.js:82` sorts
  `dockParts().slots` in place inside a check; use `.slice().sort(...)` as
  `slotNames` does.
- S2-03 (nit, history only): df4451f's message says the dock "starts with
  the first pinned (or running) app"; a recent app can lead too. Code and
  schema text are right (17a0920); no history rewrite.

### Clock on the right (loop clock-r1 review leftovers; record in `docs/loops/clock-r1/`)

**Clock: REVIEW-V1 nits (V1-01..V1-03; no concrete trigger)**
- V1-01 (nit): another extension that moves the date menu itself and is
  enabled after ours would contend with us; we take the clock back only on
  the next session-mode `updated` or right-box `child-added`
  (`src/clock/placement.ts:131-191`). Note it in user docs if ever reported;
  no code change.
- V1-02 (nit): another extension that sets
  `Main.messageTray.bannerAlignment` is overwritten at our enable and after
  every `updated` (`src/clock/placement.ts:199-202`); the shell does the same
  on every `updated`. Todo only.
- V1-03 (nit): if the clock's origin parent were destroyed while we are
  enabled, `stop()` would insert into a disposed actor
  (`src/clock/placement.ts:167-170`). Not reachable in 50.1 (the origin is
  the panel's centre box). Optional fix: watch `destroy` on the origin
  parent and drop the restore.
- Upstream (GNOME Shell 50.1, not ours): `DateMenuButton._sessionUpdated`
  (`dateMenu.js:999`) replaces its calendar event source on every
  `updated`; a mode flip within ~10 ms disposes the new `DBusEventSource`'s
  proxy before `init_async` returns (`calendar.js:218`), logging
  Gjs-CRITICALs. Seen only with the probe's fast mode flips; for Brandon to
  report upstream if he wishes.

### Stacks (loop stacks-r1 review leftovers; record in `docs/loops/stacks-r1/`)

**S1: REVIEW-S1 K1 (no concrete trigger)**
- K1-NIT (nit): `src/dock/stacks/edit.ts:36` says the move target is
  "clamped", but `move` with `to: NaN` goes to the end (`edit.ts:97`).
  Document it or treat NaN as no move. No caller passes NaN.

**Pre-existing (seen by BUILD-S2, reproduced at 0e8a010 with no stack code)**
- Clutter-WARNING "Spurious clutter_actor_allocate … efny-dock" when the
  extension is disabled right after `dock-enabled` turns on (6/6 headless
  rounds). No visible consequence; the smoke probe now settles before
  disabling. Investigate the dock's allocation on a fast enable/disable.

**S2: REVIEW-S2 K2 (no concrete visible trigger)**
- K2-01 (nit): a Folder-display stack tile's icon is not normalized (DK-24
  normalizes Show Apps and Trash) — `src/dock/stacks/dock-stacks.ts:90-91`
  passes `gicon: null`. Fix: for `tileContent(...).kind === 'folder'` pass
  `snapshot.folderIcon` as the look's `gicon`. No mismatch measured yet;
  Brandon to judge by eye.
- K2-02 (coverage): `src/dock/stacks/folder-stack.ts:224-278` stale-read /
  stale-thumbnail token checks, folder-gone cancelling a read in flight and
  the `update()` ready guard are pinned only indirectly by the smoke. Fix:
  move the "apply only the latest" bookkeeping into a pure helper, or make
  `FolderStack` take injectable read functions, and node-test it.
- K2-03 (nit): a missing download dir's tile shows the plain `folder` icon,
  not `folder-download` (`folder-stack.ts:105`; the themed icon is learnt
  only from a successful read). Fix: seed `#folderIcon` with
  `folder-download` when `entry.downloads`.
- K2-04 (nit, report only): build-s2.md's first-run slots INFO line came
  from a stacks-only harness run, not the full smoke.

**S6: REVIEW-S6 K3 (no concrete visible trigger)**
- K3-01 (nit): `isStackCommand` (`src/dock/stacks/stack-menu.ts:119-121`)
  is exported and tested but unused; `runMenuCommand` routes stack commands
  by an explicit `case` list (`menu-commands.ts:153-157`). Use it there or
  delete it and its test.
- K3-02 (product call, for Brandon): Show in Files is insensitive for an
  unreadable folder or a path that is a file (`stack-menu.ts:77,98-101`);
  `ShowItems` would still open the parent with it selected. Option: make
  Show in Files sensitive unless the status is `not-found`.

**S7: REVIEW-S7 K4 (no concrete visible trigger)**
- K4-03 (nit): a rebuild caused from outside (the dock menu's Remove) while
  the prefs window's focus is on a row button or Add drops keyboard focus
  (`src/prefs-dock-stacks.ts:118-123`). Fix: remember the focused row's
  path and control before rebuilding and refocus it.
- K4-04 (nit, report only): build-s7.md says `destroy` disconnects the row
  buttons' signals; they go away with their widgets instead (as the code
  comment says).
- K4-05 (nit): if `set_value` fails (key locked down) `pending` stays set
  and a later rebuild applies a stale focus target
  (`src/prefs-dock-stacks.ts:86-91`). Fix: clear `pending` when `set_value`
  returns false.

**S8: REVIEW-S8 K5 (no concrete visible trigger)**
- K5-01 (nit): the Applications tile's glyph `St.Icon`
  (`src/dock/stacks/tile-icon.ts:64`, `apps-model.ts:35`) has no fallback;
  in a theme without `view-app-grid-symbolic` St draws `image-missing`
  over the folder. Fix: `Gio.ThemedIcon.new_from_names(['view-app-grid-symbolic',
  'view-grid-symbolic'])`, or skip the glyph when the theme lacks it.
- K5-03 (coverage nit): `tests/headless/dock-probe/stacks-apps.js:149-150`
  "no more re-reads than signals" is weak (the six-signal burst check at
  `:153-158` carries the guarantee); `DockStacks.#syncApplications`,
  `isAppItem`, `#source` have no node test (probe only).

**S5: REVIEW-S5 K6 (no concrete visible trigger)**
- K6-04 (coverage): `src/dock/stacks/list-view.ts:225` (teardown cancels
  thumbnail/subfolder lookups) and `:181` (a submenu reads once per open)
  are pinned by neither node nor probe. Fix: probe a close during a
  subfolder read, and count `readSubfolder` calls per open.
- K6-05 (nit): a List opened before the stack's first read shows
  "Loading…" until reopened (`list-view.ts:70`, `list-model.ts:97`). Fix:
  while loading, watch the stack and re-render once ready.
- K6-06 (nit): one thumbnail `query_info_async` per built row on every open
  (up to 200; `list-view.ts:163-167`), including rows below the scroll
  page. Fix: query rows as they enter the page, or cache per stack refresh.

**S3: REVIEW-S3 K7 (no concrete user trigger)**
- K7-03 (nit): an open Grid keeps the room/columns it opened with across a
  reanchor (`grid-view.ts:122-133`); only an outside icon-size write of
  > 24 px while open could push a full-height Grid past the work area. Fix:
  recompute the room in `reanchor`, re-render the level if the layout
  changed, keep scroll and focus.
- K7-04 (coverage): an edge change with a view open closes it (DK-49) but is
  not probed. Add: Grid open, `dock-position` to left, closes cleanly.
- K7-06 (nit, HiDPI): inline St lengths built from scale-multiplied metrics
  (`grid-cells.ts:94` frame radius, `:248-249` ring radius) would scale
  twice at a factor > 1. Build the CSS from unscaled tuning values.
- K7-07 (coverage): node mutants that survive — `#read` ignoring `#gone`,
  pivot at centre (probe-only), new anchor per rebuild (probe-only), follows
  list not cleared on detach. Add a probe check that closing during a slow
  subfolder read leaves no later render.
- K7-08 (record): build-s3.md was left with placeholders (ARCH78/ARCH93,
  PROBEMUT, SCRATCH, PSLINE) because the builder's session ended while its
  archived-tree smokes ran; REVIEW-S3's smoke of frozen 78ff7d5 (777/777)
  supersedes them.

**S4: REVIEW-S4 K8 (no concrete user trigger)**
- K8-04 (nit): a close from part-way (Escape at p = 0.3) still runs the full
  266 ms (`fan-motion.ts:141-147`). Scale by `from`, e.g.
  `max(80, FAN_DURATION_CLOSE · from)`; not measured.
- K8-05 (nit): the Fan's room and pill widths are fixed at open; `reanchor`
  only moves the origin (K7-03's counterpart). Recompute room/pill widths
  (and the K8-02 shift) on reanchor, rebuild rows if they change.
- K8-06 (coverage): no live probe of a short work area or a left-edge
  stack (node-only); add a second smoke monitor height or an icon-size
  step.
- K8-07 (process): REVIEW-S4's first D-Bus gate attempt ran with an
  unsplit zsh env string (no scratch HOME/XDG, no memory GSettings backend)
  on a private bus; the reviewer checked nothing in the live config
  changed, then reran correctly. Gate snippets in briefs should use bash
  scripts or arrays.
- Applications Fan control reads "N more in Applications" (the Grid's
  `overflowLabel` rule) nearly always; Brandon may prefer the fixed
  Open "Applications" (one line in `fanEntries`).
- FIX-K8 decision 4: on short work areas the Fan's top control pill can be
  middle-truncated (e.g. "7 more in Files" at 99 px on 1050 px); Brandon
  may prefer dropping one more item instead.

**Exit gate K9 (no concrete user trigger)**
- K9-01 (coverage): `edit.ts:101` move past an ignored entry is untested
  (mutant survives). Add stored-order tests both directions.
- K9-02 (nit): `folder-stack.ts:216-227` a coalesced flush cancels the read
  in flight; a long burst on a folder that reads slower than 1 s starves
  re-reads. Mark stale instead of cancelling; re-read once after.
- K9-04 (nit): `edit.ts:84-91` re-adding `~/Downloads` after removing it
  stores the absolute path, not `xdg:download`. Store the token when
  `isDownloadDir`.
- K9-55 (nit, HiDPI; extends K7-06): Grid `St.Icon icon_size` from scaled
  metrics (`grid-cells.ts:238,252`), chevron size from stage px
  (`tile-states.ts:115-117`). Pass logical sizes.
- K9-56 (nit): `ListView.reanchor` keeps the height cap from open
  (`list-view.ts:109-132`); re-run `#cap` in `reanchor`.
- K9-57 (nit): a rebuild with a view open re-runs the 67 ms crossfade on
  the new tile (brief icon flash). Attach an open stack's tile without
  easing.
- K9-58 (nit): `#leaving` holds one view; the next self-close `close()`s
  the previous (`view-host.ts:230-236`). Keep a set.
- K9-59 (nit): `#closedByView` ignores `closed()` called synchronously
  inside an opener (`view-host.ts:201,230-231`). Match by key while unset.
- K9-60 (nit): Grid subfolder reads share one cancellable
  (`grid-view.ts:60,229`); a cancellable per level.
- K9-61 (coverage): FIX-K9 added the probe steps for K9-51..54 and
  K9-03; still unpinned: K9-57's crossfade flash and the List/Grid side of
  K9-56/58/59/60.
- K10-01 (doc): `coalesce.ts:14-21` says `changes-done` comes "once per
  file finished, never once per write"; GLib also emits a virtual hint
  after a ~2 s write pause (measured), so a stalling writer re-reads once
  per stall under every sort (still coalesced). Reword; optional node test
  with a virtual hint mid-write. (DK-49 wording already corrected.)
- K10-02 (nit): the Fan's tile box at open (`view-host.ts:215`,
  `fan-view.ts:226`) is not refreshed by `reanchor` during the 266 ms
  opening; and the host constructor's `slotsMade()` runs outside
  `index.ts`'s `isolated(...)` wrapper, so a throw there would abort the
  dock build rather than be logged. Re-read the box in `reanchor` while
  opening; wrap the constructor call.

**Pre-existing (found while checking S5, base fefc119 shows it too)**
- Two `Clutter-CRITICAL clutter_actor_set_allocation_internal: assertion
  '!isnan (box->x1)…'` lines in some headless smokes, in the `overview drag`
  phase, right after the extension's overview-shadow feature adds a shadow
  ("Adding shadow for Efny probe loose 1 in overview") and before
  "Can't update stage views actor … Shadow (Overview) … needs an
  allocation". Intermittent (about 6 of 9 runs). Not the dock or stacks;
  investigate the overview-shadow actor's allocation.

### Stacks live test (2026-12-13; loop stacks-r2; record in `docs/loops/stacks-r2/`)

Measurements: `docs/plans/stacks-spikes/P0.4.md`. Items are LT-S1..LT-S6.
All six built on extension `tester/stacks-r2` @ cf01ca4 (loop stacks-r2,
reviews K11 and K12 PASS); not installed, so not yet checked on Brandon's
display.

- [x] LT-S1 (f7e5b94, 9df1f53) Grid labels collide with icons. Icons render at different
  sizes (Disks, Document Viewer, Help, Settings, Warp, RustDesk), and the
  label sits at a fixed offset from the cell's center, so big icons overlap
  their label (RustDesk's white label disappears on its white icon). Fix:
  run grid icons through the dock's LT-01 normalization into the fixed
  80pt icon box, then place the label below that box with a gap.
- [x] LT-S2 (f7e5b94) The Grid title ("Applications") sits on the panel's top
  border. Fix: put it inside the panel, top center, above the first row
  (P0.4).
- [x] LT-S3 (133641d) The Applications stack shows an `Open "A…cations"` tile in the
  Grid and an "Open Applications" item in its right-click menu. It is not a
  folder, so remove both for the Applications stack only. Folder stacks
  keep both.
- [x] LT-S4 (b12454c) The Fan close pops: labels vanish at once, and items slide to
  the tile at full size and opacity, then disappear. Fix: make the close
  our own open played in reverse, per P0.4. Items move toward the tile on
  an ease-in-out curve (~185 ms) while the arc straightens; icons and
  labels shrink; labels fade out by ~65% of the distance. Folder mode: the
  final pile fades into the folder icon over the last 2-3 frames. Stack
  mode: icons stay opaque and drop into the pile. The Fan open is approved
  as is; do not change it.
- [x] LT-S5 (a278acd) Make the Grid open and close match P0.4. The panel grows out
  of the stack tile with its bottom edge near the tile and fades in over
  the first ~3 frames (P0.1 open curve). It shrinks back into the tile and
  stays opaque until it is down to ~30% of its size (P0.1 close curve).
  Brandon flagged the Grid animation; check our current behaviour against
  this and fix any difference.
- [x] LT-S6 (e30715e) The dock's magnification drops the moment a stack tile is
  clicked and snaps back when the stack closes. On macOS it stays frozen
  from the click until the Fan or Grid is dismissed. Fix: hold the
  magnification state while a stack is open. On close, resume pointer
  tracking with the normal eased animation, so the dock relaxes smoothly
  if the pointer has left.

Approved as built (do not change): the Fan open layout and motion, and the
stacked-files pile on the tile.

### Stacks live test review leftovers

- [ ] Headless smoke at 2x scale: run with `scaling-factor=uint32 2` in the
  test keyfile, and about a dozen probe checks fail. That is not breakage:
  they compare against 1x values (`GRID_METRICS`, icon fit "want 40.32",
  pointer offsets). Make the probes scale-aware, then add a 2x smoke pass,
  because devpc runs at 2x and the Grid title offset bug only showed there
  (2026-12-13).

- [ ] K11-L01 Fan room vs DK-51: `fanRoom` (fan-layout.ts:106) always
  reserves the top slot for a control, but the Applications stack has none
  when every app shows. On a short work area (room < 13), an Applications
  Fan with exactly room+1 apps shows room apps plus "1 more in
  Applications" where the last app could have gone. The app is still
  reachable through the control (GRID's note). Count room without the
  control slot for Applications, or accept it.
- [ ] K11-L02 `src/dock/view.ts` is 304 lines (the rule is about 300).
  Move `holdMagnification`/`setDrag` helpers out at the next touch.
- [ ] K11-L03 DK-52 is sampled live only for the List (stacks-relax.js).
  Add dock-scale samples for a Fan and a Grid held open, a slot rebuild
  while held, and the overview showing while held.
- [ ] K11-L04 On resume the bump moves at once from the frozen x to the
  pointer's x at the frozen strength (when the pointer moved along the dock
  while the view was open). This matches how motion is followed, but check
  it live with Brandon; ease x if it reads as a snap.
- [ ] K11-L05 The first open of a large Applications Grid measures each
  app icon synchronously as its rows are built (DockIconFit). Time a cold
  open with ~100 apps in a probe (the headless grid has 37).
- [ ] K11-L06 Stack-mode Fan close: the icons land opaque at 0.91 on the
  tile and the fan is then destroyed over the tile's pile. Check live (or
  render a frame pair) that the hand-over to the pile shows no swap
  (P0.4: the last one lands on the pile's top icon).
- [ ] K11-L07 A Fan closing by itself (`#leaving`) keeps animating over
  the overview or a system modal for its remaining 150-185 ms, because
  `closeAll` does not close `#leaving`. Consider closing it there.
- [ ] K11-L08 The open-during-close hand-off is checked live for progress
  continuity only. Add label and icon look samples to stacks-fan-close.js.
- [ ] K11-L09 LT-S2 is verified headless at scale 1 only. Confirm the
  title's place on Brandon's display and scale (GRID's note).
- [ ] K11-L10 `set()` while held keeps the old `#x` across a layout
  change (an app started, tiles moved), so the frozen bump can sit a tile
  off until the view closes. Map x through the old tile index, or accept
  it.
- [ ] K12-L01 `DockMagnification.set()` while held (magnification.ts:99)
  keeps the frozen state only when the ramp was heading for 1; a hold
  taken mid-relax (target 0, m > 0) snaps to rest on a slot rebuild while
  held. Not reachable by a pointer click today (the pointer is on the tile,
  target 1); keep the frozen m whatever the target if a hold is ever taken
  another way (keyboard, a menu).
- [ ] K12-L02 An icon theme change while a Grid is open: `DockIconFit`
  clears its cache and the dock re-makes its slots, but the open Grid keeps
  the old theme's fits and sizes (`GridBody` builds cells once) until it is
  reopened. Re-lay the open page on `icon-theme-changed`, or accept it.
- [ ] K12-L03 (refines K11-L06) Stack-mode Fan close: at p = 0 every row
  sits on the tile's centre fully opaque, and the row added last (the top
  control's Open circle, or the last item) is drawn on top, so the frame
  before teardown shows that over the pile rather than the pile's top icon
  (P0.4: "the last one lands on the pile's top icon"). Render the last two
  frames; if it shows, raise row 0 to the top for the close (the open is
  approved and need not change).

#### K13 (review of cf01ca4..6d0ade6)

- [ ] K13-L01 Four files touched in this range sit at exactly 300 lines
  (`magnification.ts`, `grid-cells.ts`, `grid-view.ts`, `fan-view.ts`), so
  the next change to any of them breaks the size rule. Split at the next
  touch (for example, `#follow`/`#held` out of `magnification.ts`, the
  frame and title placement out of `grid-cells.ts`).
- [ ] K13-L02 `grid-frame.ts` decides whether to draw the notch with the
  inner stroke's radius and half-width (`along ± hw` against `r`), while
  `BoxPointer._reposition` uses the outer `-arrow-border-radius` plus half
  the base. The two can't disagree today, because BoxPointer moves the box
  when it corners the arrow, so `along` lands near 0. That holds only
  because of this side effect. Derive the test from the same numbers as
  BoxPointer, or comment on why it is safe.
- [ ] K13-L03 No node or probe test covers `mainLoopTimer` in
  `shell-env.ts`: a cancel after the timer ran, a cancel twice, and
  `later(0)` (clamped to 1 ms). The controller tests use a fake timer.
- [ ] K13-L04 Nothing in the smoke checks the Grid's inner-stroke notch
  (`grid-frame.ts`): where it is, that a cornered pointer has none, and
  side docks. A render of the panel's pointer region on a bottom, left and
  right dock would catch K13-01 and any edge mix-up.
- [ ] K13-L05 `RunningSettle`: an app that is not pinned but shows in the
  Recent section stays there (no running dot) for the 300 ms before it
  moves to the running section (`model.ts` drops running apps from
  Recent). Check it live with Brandon. It only shows if Recent is on.
- [ ] K13-L06 `index.ts` now keeps both `parts` and `runningParts` for the
  same `DockInteractions`, only so the probe can reach `stackViews()`.
  Fold them into one at the next touch.

#### K14 (exit review of cf01ca4..35447de)

- [ ] K14-L01 `RunningSettle` "an app that stops is forgotten" has no
  test: deleting the `#shown` clean-up for stopped apps
  (`running-settle.ts`, `if (!live.has(id)) this.#shown.delete(id)`)
  leaves every node test passing. Without it, an app that once showed and
  later flashes a window at login would show at once. Add a test: shown,
  stopped, run again, pending for 300 ms.
- [ ] K14-L02 `CursorFollow` (`cursor-follow.ts`) and the
  `#held`/`#syncCursor` wiring in `magnification.ts` are covered only by
  the probe (stacks-live-dock.js, stacks-relax.js). Add a node test with a
  fake tracker: `set(true)` twice connects once, `set(false)` disconnects,
  and magnification turned off and on while held.
- [ ] K14-L03 K11-L03, K11-L04, K11-L10 and K12-L01 describe DK-52's
  freeze (`heldLayout`, resume from the frozen x), which DK-57 removed.
  Close them as obsolete (K11-L03's Fan/Grid samples are now in
  stacks-live-dock.js).
- [ ] K14-L04 The rise is fixed at the click (DK-57). A click near a stack
  tile's edge (the tile less magnified than at its centre) and then the
  pointer moved to the tile's centre grows the tile a few px past the
  rise, towards the Grid's pointer and the Fan's origin. Check live with
  Brandon whether they ever touch.
- [ ] K14-L05 `GridFrame.#pointer` takes the box's origin from the sum of
  allocations up to the stage, so it ignores any translation on the panel
  or its parents (none today). Note it in the comment, or add the
  translations, if the panel is ever slid in.
- [ ] K14-L06 One of K14's two smoke runs on 35447de (r1) logged 213
  `St-CRITICAL st_widget_get_theme_node ... not in the stage` lines, all
  on Ubuntu Dock's widgets (`dashtodock*`, `DockDash`, `DockShowAppsIcon`)
  within the first seconds (coexist phase); r2 had none. The smoke does
  not fail on them (they name neither the extension nor the probe). Find
  whether turning Ubuntu Dock off at start races its own setup, and
  whether base 840a41d shows it too.

### cabbie install and doctor (2026-12-13)

- [ ] `cabbie doctor` "input group": PASS when logind's uaccess ACL already
  gives the session read access to the keyboards, and only WARN about
  `input` group membership (Brandon agreed 2026-12-13). Today it FAILs on
  devpc although cabbie works without the group.
- [ ] The installer runs `update-initramfs -u` on every install, even when
  `/etc/modprobe.d/cabbie-hid-apple.conf` is unchanged. Rebuild only when
  the conf was written or the initramfs lacks it.
- [ ] `crates/cabbie/tests/install_support/mod.rs` is 316 lines; split it
  under the ~300-line rule.
- [ ] Builds that get installed must not share a `CARGO_TARGET_DIR` with
  other checkouts: a shared dir linked stale workspace crates into the
  cabbie-logout install (`docs/cabbie-logout-displaychords.md`). Give
  each checkout its own target dir, or have the installer build fresh.

### gtk4-menus review leftovers (loop gtk4-inject-r1; record in `docs/loops/gtk4-inject-r1/`)

- [ ] RB-7: `snake dump` shows no gtk4-menus provenance, because dump reads
  files only and never connects to a bus. The provenance is on each item
  and in snake's focus log line. A live dump mode would be a design change
  (accepted as out of scope by the coordinator, 2026-12-20). See
  `docs/reviews/gtk4-inject-r1-R-B.md` (RB-7).

### gtk4-menus live test (2026-12-21; loop gtk4-inject-r2; record in `docs/loops/gtk4-inject-r2/`)

- [ ] Optional opt-in AppArmor local rule for confined apps (Brandon to
  decide). An app with an enforcing profile that has no rule for
  `/usr/local/lib/escapefromny/` cannot load the module: Papers
  (`/etc/apparmor.d/usr.bin.papers`) is denied opening
  `libefnygtk4menus.so` (kernel `apparmor="DENIED" operation="open"`, GIO
  `Failed to load module`) and runs without it; snake falls back to the
  harvest. Ubuntu's profiles include a site-specific
  `/etc/apparmor.d/local/<profile>` file where such a rule could go. Open:
  whether to offer it at all, for which apps, and how the installer would
  add and remove it. Nothing changes policy today
  (`crates/gtk4-menus/README.md`, Limitations; `install/README.md`).

### Empty exported menubar (loop gtk4-inject-r3, G2; record in `docs/loops/gtk4-inject-r3/`)

- [ ] The fill watch for an empty GMenuModel export subscribes to group 0
  and the groups it links when the watch starts. A group linked only
  later (an app that first adds an empty menu, then fills that menu in
  place) is not subscribed, so filling it raises no refresh until the
  next focus. The module rebuilds its whole top level on every
  refill, so this does not affect it. The same holds for a group that
  only a linked group links (a top-level menu whose section lives in a
  third group): it is neither subscribed nor part of the watch's
  check, when it starts, for a fill that came before it. Such a fill is
  missed until the next focus; nothing is refreshed wrongly. Fix: on
  each `Changed`, and after the first Starts, also subscribe to newly
  linked groups (`snake/src/watch/fill.rs`, `start_fill_watch`;
  `docs/plans/menu-sources.md`, Menu resolution).
- [ ] dbusmenu: the layout watch's message stream starts after its
  AddMatch calls, so a LayoutUpdated sent between the two is not seen
  (any dbusmenu app, not only an empty one). For a fallen-through
  export the watch's one re-read after the stream starts covers a fill
  in that gap; for an export with items it is not covered (as before
  gtk4-inject-r3). Found by reading the code (FX-B), not reproduced by
  a test. Fix: open the stream with
  `MessageStream::for_match_rule`, as the fill watch does
  (`snake/src/watch.rs`, `start_layout_watch`).

## Backlog

**GMenuModel full tree pre-fetch**
Currently GMenuModel submenus are lazy-loaded via `OpenSubmenu`. Could follow
Fildem's approach of `Start([0..1024])` to fetch all groups upfront, similar
to how we pre-fetch the full dbusmenu tree. Risky — apps may expect the
Start/End subscribe lifecycle. Do last, if ever.

## Done

- Dock LT-03: Debugging group with the overlay switch on the Dock tab
  (loop dock-r2, `tester/dock` 97cc83d) ✓
- Dock LT-04: macOS-style autohide; intellihide removed (ecc93e2, c041f7e,
  dfede60, 3ed68bc; plan wording meta 25da463) ✓
- Dock LT-01: icon normalization from the opaque box, ±20% cap, opt-out
  key `dock-icon-normalize-skip`, visible edges aligned (91de25d, 6492344,
  5ebc563, 4f8081c) ✓
- Dock LT-02: our dock in the overview in place of GNOME's dash, DK-25
  (5dc8ee5, 6b79703, 3c2c94c, 86cf555; exit fixes e425a74, 51fc4f9,
  2255caf; plan meta 93de5f0). DK-17 not retired (DK-28) ✓
- Daemon install script and systemd user unit (daemon/install/) ✓
- Toggle states (checkmarks & radio buttons) ✓
- Live enabled/toggle state updates via org.gtk.Actions.Changed ✓
- Dbusmenu ItemsPropertiesUpdated signal ✓
- Dbusmenu visible property filtering ✓
- Dbusmenu Event('opened') on submenu open ✓
- Expanded window actions in app menu ✓
- Debounced MenusChanged + layout watch dedup ✓
- Normalize app name display ✓
- Default menus for no-menu apps ✓
- sendAccelerator fix (Clutter.KEY_* constants) ✓
- Retry timer infinite loop fix ✓
- Custom menu configs per app (config.rs + configs/ directory) ✓
  - JSON configs in ~/.config/escapefromny/apps/, case-insensitive lookup
  - Three action types: accel (keybinding), url (open URI), exec (shell cmd)
  - Insertion-ordered menus (indexmap), all fields optional
  - 33 unit tests
- Google Chrome starter config ✓
- Extension url/exec activation (Gio.AppInfo + GLib.spawn) ✓

## Dropped

**GTK module plumbing** — appmenu-gtk-module, GTK_MODULES,
UBUNTU_MENUPROXY and Gtk/ShellShowsMenubar. GTK4 has no loadable modules
and the module is unreliable on Wayland (2026-12-07; see
docs/plans/menu-sources.md).

**HUD-style fuzzy search** — Cool feature (macOS has it via Help → Search)
but heavy extension UI work for uncertain payoff. Revisit if extension gets traction.

**Caching by app ID** — No visible flickering to fix. Solving a non-problem.

## Known Limitations

- **Electron apps with frame: false (e.g. GitKraken)**: Render menus
  entirely in HTML inside a Chromium web view. Create empty dbusmenu
  skeleton nodes on DBus (/com/canonical/menu) but never populate them —
  no interfaces, no children. GTK settings like ShellShowsMenubar have
  no effect since the menus aren't GTK widgets. Cannot intercept or hide.
  The only real fix is libglobalmenu + app developer adoption.

- **KDE/Qt6 apps**: Don't export menus without `plasma-integration` package,
  which pulls in Breeze theme. No lightweight Qt6 dbusmenu activator exists.

- **appmenu-gtk3-module**: Installed but doesn't activate for Nemo on GNOME
  even with GTK_MODULES set.

## Reference

- Fildem (prior art): `/home/tester/work/checkout/fildem`
  (github.com/gonzaarcr/Fildem)
- vala-panel-appmenu (XFCE/MATE prior art):
  https://gitlab.com/vala-panel-project/vala-panel-appmenu
  Uses unity-gtk-module backend. Good reference for install steps and
  ShellShowsMenubar configuration across DEs.

### System menu review leftovers (loop system-menu-r1; record in `docs/loops/system-menu-r1/`)

**S1: review round 1 of 840a41d..88ca87f (no concrete trigger; DK-15)**
- S1-L01 (nit, rule): `schemas/org.gnome.shell.extensions.escapefromny.gschema.xml`
  is 321 lines after both blocks (289 at 840a41d), over the ~300-line limit.
  Split per feature is not possible for one schema id; either accept it as the
  one exception or trim descriptions.
- S1-L02 (minor, pre-existing with the global menu): after a session-mode
  `updated` that keeps the extension (not lock/unlock), panel.js `_updateBox`
  re-inserts the hidden pill at `nChildren`, i.e. after the global menu's
  container. Switching the system menu off after that shows Activities after
  the app menus, not in its old slot (`src/system-menu/pill.ts:59`). No such
  mode change happens in a normal user session (lock disables the extension and
  resets the order). Fix if wanted: remember the pill's index at `start()` and
  put it back there in `stop()`.
- S1-L03 (minor): `src/system-menu/button.ts:131` sets `fallback_gicon` only for
  theme names. A picked file that is named `.svg`/`.png` but is not a valid
  image, or that is deleted after it was resolved, draws an empty button (no
  icon, still clickable) until the setting changes. Fix: always set the skull as
  `fallback_gicon` (St uses it when the gicon fails to load).
- S1-L04 (minor): `src/system-menu/button.ts:117` relies on the first draw being
  non-empty; `PopupMenu.open()` refuses an empty menu, so if at enable nothing is
  shown (no Settings, every `can*` still false, log-out locked down) the menu
  never opens even after gnome-session fills `can*` in. Not reachable on devpc
  (Settings installed). Fix: redraw on SystemActions `notify::can-*`, or always
  keep one entry.
- S1-L05 (nit): `src/prefs-system-menu-model.ts:48` `iconIndex` shows "File…"
  and the file name for any absolute path, while the bar shows the skull for a
  path that is not `.svg`/`.png` (only settable with gsettings). Use the same
  `isImagePath` rule as `icon.ts`.
- S1-L06 (nit): `src/system-menu/button.ts:183` routes Log Out by `canLogout` as
  read at open; if it turns false between open and click, `activateLogout()`
  throws (logged) and nothing happens. Route by the live value at activation.
- S1-L07 (nit): `src/system-menu/index.ts:33` `usableFile` runs a synchronous
  `query_info` on the shell's main thread at each icon change; a path on a
  stalled network mount would block the shell briefly. Accept, or check
  asynchronously.
- S1-L08 (coverage): the probe opens the menu with `menu.open()` only; keyboard
  opening (Return/Down on the button) and Left/Right between panel menus are not
  probed. Read in popupMenu.js: the items are replaced in `open-state-changed`
  before focus moves, so it works; a probe step would pin it.
- S1-L09 (coverage/timing): the merged probe took 429 s of its fixed 540 s budget
  (`tests/headless/dock-smoke.sh:222`, `timeout 565`) in review S1; the next
  phase added should raise the budget or the smoke will time out.
- S1-L10 (nit): the prefs tab icon `start-here-symbolic` (`src/prefs-system-menu.ts:125`)
  is the Ubuntu logo under Yaru; the skull would match the default choice.

**S2: exit review round 2 of 840a41d..88ca87f (no concrete trigger; DK-15)**
- S2-L01 (coverage): S1-L08 is now verified live (review S2 ran an extra
  scratch probe step on 88ca87f: focus the button, Down opens the menu with
  focus on About This Computer, Down moves to Settings…, Return activates it
  through the recording port and closes the menu, Escape closes with nothing
  activated; all passed). Adopt such a step in
  `tests/headless/dock-probe/system-menu-items.js` (inside the recording-port
  block, after the activation loop) to pin it.
- S2-L02 (nit, check by eye): the hint label reuses the global menu's
  `.escapefromny-accel` (`resources/stylesheet.css:41`, fixed
  `rgba(255, 255, 255, 0.4)`). The Ubuntu session mode sets
  `colorScheme: prefer-light`; if Yaru draws the bar's popup menus light, the
  hint (and the global menu's keys) would be faint. Not measured; look at
  ⌃⌘Q in the menu on devpc, and if faint use a colour that follows the menu
  (e.g. the popup item colour at reduced opacity).

### Monorepo review leftovers (loop monorepo-r1; record in `docs/loops/monorepo-r1/`)

Paths are in the new code repo (`escapefromny-mono/escapefromny`) or data
repo (`escapefromny-mono/configs`). Not findings: no concrete trigger
(Brandon's cadence). Details in `reports/review-m1a.md` and `review-m1b.md`.

**M1-A (installer side, reviewed at 8967e68)**
- M1A-L01 (coverage): no test for `dconf read` failing (`install/lib/gnome.sh:78`); the run must refuse, not set `keyboard-enabled` (mutant survived).
- M1A-L02 (coverage): no test for INT/TERM cleanup of the build dir (exit 130/143); true today, nothing holds it (mutant survived; dash leaves the build dir without the trap).
- M1A-L03 (coverage): `install-tests` `data::a_failed_copy_leaves_the_installed_tree_and_installs_nothing_more` does not change the configs before the failing copy, so "left as it was" cannot be told from "replaced with the same"; weaker than snake's original.
- M1A-L04 (design): an unreadable `/etc/libinput/local-overrides.quirks` refuses a plain `install` and `--without-keys` on a machine that never had cabbie (`install/lib/keys.sh:16`); deliberate and tested, but it blocks snake and the extension.
- M1A-L05 (minor): uninstall disables the extension and runs `reset.js` before `stop_unit` (`install/lib/main.sh:71-73`), so a later refusal says "nothing was removed" after the extension was disabled and window buttons reset.
- M1A-L06 (nit): `keyboard_enabled_if_unset` treats any value `dconf read` returns as the user's, including one from a system dconf db (`gnome.sh:79-82`).
- M1A-L07 (minor): a `--with-keys` dry run reads `keyboard-enabled` through the installed extension's schemas (`gnome.sh:62`); an installed extension too old to have the key makes the dry run fail (`cannot read`); the real run is fine.
- M1A-L08 (nit): tsc leaves node's `node-compile-cache/` in `$TMPDIR` after an install.
- M1A-L09 (nit): root `justfile` header still says "cabbie developer recipes"; its `install` comment does not say it builds and installs snake and the extension too.
- M1A-L10 (minor): in `<mono>/escapefromny`, `extension/node_modules` is a symlink to `extension-wb`'s (an old worktree), so a real install there compiles with another checkout's tsc and typings (sources are still this checkout's). Run `npm ci` in place before the coordinator's install.
- M1A-L11 (nit): `install/lib/build.sh:38-42` checks cargo, tsc and glib-compile-schemas but not `node`.

**M1-B (history, workspace, formats, data, extension defaults; reviewed at 8967e68 / 93fecce)**
- M1B-L01 (decide): snake now builds with cabbie's root `[profile.release]` (lto fat, codegen-units 1, strip symbols): stripped panics, slower link. Not in MR-4.
- M1B-L02 (minor): an unversioned user borders file with a non-object top-level `format` (e.g. a string note) now counts as versioned and is refused whole; at daemon master it was ignored.
- M1B-L03 (decide before a format 3): `{"format": 3, "defaults": ...}` reads as a legacy menu (the M1-6 rule), against MR-8's "never half-read".
- M1B-L04 (nit): an unversioned `names.json` repeating a key with an earlier non-string copy now names apps (last wins); master named nothing. Harmless.
- M1B-L05 (minor): `[borders] skipped: ...` is logged on every GetBorderConfig (every focus change) while a borders file is unusable; `[names]` is deduplicated.
- M1B-L06 (coverage): `scripts/test-no-tokio.sh` has no case for a feature-gated optional tokio or for `cargo tree` failing another way (mutants survived).
- M1B-L07 (minor): snake's `config::tests::configs_dir()` checks only `menus/`; missing `accels/` or `borders/` fails with a plain I/O error instead of the MR-7 message.
- M1B-L08 (docs): `docs/history/README.md` does not say filter-repo rewrote old SHAs inside 8 commit messages (daemon 21ffc0b, 4e7c29d, 8631f72, ccd89f4, e941bee, f7508d3; extension 1411a95, a37f0f9).
- M1B-L09 (nit): data repo still has `borders/.gitkeep` next to `rustdesk.json` (the installer filters it).
- M1B-L10 (record): r2.md's "967 commits" should read 969.
- M2A-L01 (tests): no test puts a loaded `fnmode` under DESTDIR, so nothing holds that a staged install/uninstall never writes the live `/sys/module/hid_apple/parameters/fnmode` (`install/lib/hid-apple.sh`; mutant X40 survived). Code is right today.
- M2A-L02 (tests): `Real::access` (`crates/cabbie/src/doctor/real.rs`) has no test that a write check asks `W_OK` (mutant D6 survived).
- M2A-L03 (installer): uninstall still disables the extension and runs `reset.js` before `stop_unit`, so a later refusal comes after the extension was reset (same as M1A-L05).
- M2A-L04 (docs): `docs/acceptance/install.md` §3 says enabling the extension happens in cutover §3 after Toshy stops, but the installer enables it in step 3, before cutover §2 stops Toshy.
- M2A-L05 (assets): `install/cabbie.quirks` comment still says "`just install` merges this section" (cosmetic; the block is found by markers, so changing it is safe).
- M2A-L06 (docs): README and `install.sh` usage say a dry run "runs none"; it runs read-only commands (incl. `gsettings get`, `dconf read`) and makes and removes one temp file. One sentence would make it exact.
- M2A-L07 (docs): `docs/cabbie-logout-displaychords.md:100` shows the old `CABBIE_BIN=… sh install/install.sh install`, which the new installer refuses.
- M2B-L01 (history): `git log --follow crates/snake/src/config/borders/mod.rs` stops at 0636a4d (the split of `borders.rs` is not seen as a rename); `git log -- crates/snake/src/config/borders.rs` still has the old history.
- M2B-L02 (tests): `no-tokio.sh`'s "cargo failed another way" branch has no case in `test-no-tokio.sh` (same as M1B-L06).
- M2B-L03 (formats): an unversioned user borders file with a non-object top-level `format` key (say, a string note) is now read as format 1 and refused (logged; shipped file used). Documented in borders/FORMAT.md; no such files known.
- M2B-L04 (formats): a versioned names.json or borders file with a JSON syntax error counts as no file without a log line.
- M2B-L05 (tests): snake's test helper `configs_dir()` asserts only `menus/`; a data checkout missing `accels/` or `borders/` fails later with a vaguer message.
- M2B-L06 (scripts): `scripts/test-no-tokio.sh` copies the workspace into `<checkout>/target/no-tokio-selftest`, not under `CARGO_TARGET_DIR`; run in place in `/home/tester/work` that lands in the Syncthing folder (`target/` is gitignored; Syncthing's ignore not checked).
