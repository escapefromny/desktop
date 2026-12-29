# Plan: the EscapeFromNY dock

Status: approved
Owner: Brandon Sneed
Base: extension `master`
Date: 2026-12-08

## Objective

A macOS-style dock as part of the EscapeFromNY extension, so people who
come from a Mac get the dock they know without a separate extension. It
has the settings of the macOS Dock pane and no more. It targets the GNOME
version EscapeFromNY targets, is stable across that version's updates, and
fits with the menu bar and borders: one package, one preferences window.

## Why

Brandon uses Dash2Dock Animated (icedman/dash2dock-lite, GPL-3.0). It
works, but it breaks often as its author keeps changing it, and it exposes
every setting imaginable. Ubuntu Dock is stable but has no magnification.
The plan is to write a small dock we own, not to fork a large one we would
then have to strip and keep alive. (EscapeFromNY was to be GPL-3.0-or-later
when this was written, which would have allowed borrowing from it. It is MIT
now, and has no code from other docks: take none.)

## Settings (the whole list)

Modelled on macOS's Desktop & Dock pane. Defaults are a fresh Mac's,
except magnification, which is on.

| Setting | Values | Default |
|---|---|---|
| Size | slider, Small to Large | macOS default (small-medium) |
| Magnification | slider with an Off stop, then Small to Large | On, mid-range (Brandon, 2026-12-08: the motion is the pitch) |
| Position on screen | Left, Bottom, Right | Bottom |
| Double-click a window's title bar to | Zoom, Minimize, Do Nothing | Zoom |
| Automatically hide and show the Dock | on/off | off |
| Animate opening applications | on/off | on |
| Show indicators for open applications | on/off | on |
| Show suggested and recent apps in Dock | on/off | on (as macOS; Brandon keeps it off) |
| Show Apps button in Dock | on/off | on (Brandon's addition, 2026-12-12; not in macOS: shows or hides the Show Apps tile at the start of the dock, key `dock-show-apps-button`) |

Notes:
- Pinned apps are GNOME's favorites (`org.gnome.shell favorite-apps`),
  so the overview's dash and the dock agree.
- Double-click title bar is a window setting, not a dock one: it writes
  `org.gnome.desktop.wm.preferences action-double-click-titlebar`
  (Zoom = toggle-maximize, Minimize = minimize, Do Nothing = none). macOS
  puts it in this pane, so we do too.
- Minimizing always uses GNOME's scale effect and always goes into the
  app's icon. No Genie and no minimized-window tiles (Brandon,
  2026-12-08): a tile without a thumbnail is a second copy of the icon,
  and a one-choice effect setting is no setting. So macOS's "Minimize
  windows using" and "Minimize windows into application icon" rows are
  left out.
- Every position works the same (left and right are not second-class).

## Behaviour beyond settings (macOS parity, not configurable)

- Click: launch, focus, or cycle the app's windows; click on the active
  app's icon with one window does nothing (as macOS).
- Right-click menu, as macOS's:
  1. The app's open windows by title, when it has more than one.
  2. The app's own actions: the `[Desktop Action]` entries of its
     `.desktop` file (New Window, New Message, ...), the Linux equivalent
     of a macOS dock menu.
  3. Options: Keep in Dock (a favorite), Open at Login (a desktop file in
     `~/.config/autostart`), Show in Files (the app's `.desktop` file).
  4. Show All Windows (the overview, this app's windows only), Hide, Quit;
     Hide and Quit only while the app runs, Open when it does not.
- Drag to reorder pinned apps; drag off to unpin; drag files onto an app
  to open them with it; Trash at the end accepts files.
- Show Apps (Launchpad equivalent) opens the app grid.
- Minimize and the opening animation target the app's icon (window icon
  geometry is set, so GNOME's own animations land on the icon too).
- Autohide works as macOS's (Brandon, 2026-12-12): with it on the dock is
  hidden whatever the windows do. It shows while the pointer presses at the
  screen edge or rests on the dock, and while a dock menu is open or a drag
  is in progress; it hides again after a short delay once none of these
  holds. With it off the dock is always shown. There is no intellihide (no
  hiding only when a window overlaps the dock) and no option for it.
- Multi-monitor: the dock is on the primary monitor (macOS default);
  follow-the-pointer is a later question.
- Ubuntu Dock and Dash to Dock are disabled while ours is enabled; the
  user's choice is restored when ours is turned off.

## Work items

### P0: spikes (no product code)

- P0.1 Read dash2dock-lite (`dock.js`, `dockItems.js`, `animator.js`,
  `autohide.js`, `effects/`) and Ubuntu Dock: how each builds the dock
  (own actor vs reusing `Dash`), how magnification is computed and drawn,
  how autohide and struts work, what breaks across GNOME versions and why.
  Output: what to port, what to write, and which shell internals we would
  depend on (each one is an upgrade risk).

### D1: dock core
Own dock actor, favorites and running apps, click behaviour, indicators,
position (left/bottom/right), size, struts so maximized windows stop at
the dock.

### D2: magnification
The showpiece (Brandon, 2026-12-08): the magnification must move like the
macOS Dock, because that feel is what convinces a Mac user this is their
escape. Dash2Dock Animated is the closest existing match on Linux and is
the bar to meet or beat; P0.1's closed-form warp is the starting model,
not the finished one.
- P0.2 (new spike, before D2): measure the real thing. Record the macOS
  Dock on Brandon's Mac at its display's full frame rate, sweeping the
  pointer slowly and quickly across it at several Size and Magnification
  settings, plus enter and leave. Extract per-frame icon sizes and centres
  against pointer position, and fit: the size profile's shape and radius,
  how the row spreads, and the enter/leave timing and easing. Do the same
  for Dash2Dock Animated on devpc for comparison.
- D2 implements the fitted model with every constant in one tuning table,
  and a debug overlay that draws the profile.
- Accepted when the fitted curves match the recordings within a stated
  error, and Brandon, looking at macOS, Dash2Dock Animated and ours side
  by side, judges ours at least as close as Dash2Dock Animated.
- Smooth at 120 Hz on devpc, with no frame drops while magnifying.

### D3: autohide and overview
Pressure reveal, macOS-style autohide (hidden whenever autohide is on, no
window-overlap rule), overview behaviour.

### D4: menus and drag and drop
Right-click menu, reorder, unpin, file drops, Trash.

### D5: minimize
Minimize and restore animate to and from the app's icon (window icon
geometry), with GNOME's scale effect.

### D6: preferences and coexistence
The settings page (the table above, plus a last "Debugging" group with the
`dock-debug-overlay` switch, Brandon 2026-12-12), the title bar
double-click setting, disabling and restoring Ubuntu Dock / Dash to Dock.

### D7: recent apps and opening animation
Recent apps section (last three non-pinned apps), the opening bounce.

## Decisions after P0.1 (Brandon, 2026-12-08)

From `dock-spikes/P0.1.md`:
- Build our own dock on public APIs only: no shell `Dash`/`DashIcon`/
  `AppIcon`, no prototype injections. About 3,000-3,800 lines for D1-D7.
- Overview (changed 2026-12-12, DK-25): the dock stays shown and usable
  in the overview, as the Dock does in Mission Control. While it is on,
  GNOME's overview dash is hidden and given the dock's resting band as its
  height at the bottom (0 on a side), then restored exactly when the dock
  goes; no prototype injections. With autohide on, the open overview holds
  the dock shown. The Show Apps tile opens the app grid (from the window
  picker too) and closes the overview from the app grid.
- Show All Windows: the plain window picker for now (from the app grid it
  switches to the window picker; per-app filtering would need an
  injection).
- File drops: dropped. GNOME 50 Wayland gives the shell no drops from
  apps (`XdndHandler` reports hover only). Hovering a dragged file over an
  icon raises that app's window. Trash still opens on click and offers
  Empty Trash.
- Ubuntu Dock / Dash to Dock: turned off while ours is on and restored
  after, with a reconcile on the next enable for anything left off.
- Recent apps: the last three non-pinned apps launched, tracked by us and
  kept across logins (not GNOME's "most used").

## Out of scope

- Dash2Dock's extras: themes, icon effects, panel mode, custom indicator
  styles, opacity knobs, and anything not in the settings table (the
  Debugging group's overlay switch excepted).
- Stacks, badges from apps (later, if apps expose them).
- Genie effect and minimized-window tiles (dropped, see Notes).

## Open questions

- Which shell internals the dock may touch: answered by "Decisions after
  P0.1" (public APIs only; the list is in the design notes,
  DK-3).
- Size and magnification slider ranges in pixels: chosen from P0.2's
  macOS measurements in the design notes (DK-5): Size
  16-128 px, default 48; Magnification Off or a magnified size of
  16-128 px, default 88 (scale = magnified / size). Still to be tuned by
  eye by Brandon in the D2 side-by-side review.
