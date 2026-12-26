# Plan: the system menu (the "Apple menu") and the Mission Control and Launchpad keys

Status: approved (Brandon, 2026-12-13)
Owner: Brandon Sneed
Base: extension `master` (after Stacks); meta repo `master` @ 84e98c4
Date: 2026-12-13

## Objective

The Activities pill at the far left of the top bar becomes a system menu, as
on a Mac:

- an icon the user picks, in front of the app menus;
- a click opens About, Settings, App Center, power
  and session actions.

Two keys take over the jobs the pill had:

- **Mission Control** (XF86LaunchA) opens the overview;
- **Launchpad** (XF86LaunchB) opens the app grid.

## Why

- The pill is the one thing left on the bar that a Mac doesn't have. Its job
  (open the overview) moves to the keys, so the spot is free.
- Brandon's keyboards already send the Mac codes (2026-12-13, measured on
  devpc through cabbie): Fn-F3 sends `KEY_SCALE` (XF86LaunchA) and Fn-F4
  sends `KEY_ALL_APPLICATIONS` (XF86LaunchB). Once cabbie's `hid_apple
  fnmode=1` change is installed, plain F3/F4 on the Keychron send them too.
  GNOME binds neither key by default.

## Decisions so far (Brandon, 2026-12-13)

- The menu **replaces** the Activities pill outright while it is on; with it
  off, the pill comes back exactly as it was.
- **No update badges** on Settings or App Center (no PackageKit or snap
  queries).
- **No Recent Items and no Force Quit** (Brandon, 2026-12-13: taken out
  entirely).
- **Shortcut hints are shown** (Brandon, 2026-12-13), as on macOS, even though
  v1 has only one: items added later will want them.
- The icon can be set. **The default is Brandon's skull** (`system-menu/skull-symbolic.svg`,
  16×16, one `currentColor` path, eyes and nose cut out with even-odd).

## Behaviour

### The keys

- **Mission Control** (default `['XF86LaunchA']`) toggles the overview
  (`Main.overview.toggle()`).
- **Launchpad** (default `['XF86LaunchB']`) toggles the app grid, as the
  dock's Show Apps tile does. From the desktop it calls
  `Main.overview.showApps()`. On the window picker (open or opening) it
  switches to the app grid (`dash.showAppsButton.checked`), because
  `showApps()` does nothing while the overview is shown. On the app grid
  (open or opening) it hides the overview. While the overview is closing it
  opens the app grid once the close ends, because `showApps()` during the
  close only reopens the window picker. (system-menu-r1 DK-68.)
- Both are extension keybindings (`Main.wm.addKeybinding`, public API) in the
  normal and overview action modes. They live in our schema as `strv` keys, so
  they can be rebound in prefs; an empty list unbinds.
- They work whether the system menu is on or off: they are their own switch,
  default on.

### The menu

Items, top to bottom, following macOS. Separators are where macOS puts them.

| Item | Does | How |
|---|---|---|
| About This Computer | Settings at System > About | `org.gnome.Settings.desktop`'s `launch-panel` action with `('system', ['about'])` (GNOME 50: `gnome-control-center system about`); hidden if Settings is not installed |
| Settings… | GNOME Settings | launch `org.gnome.Settings.desktop`; hidden if it is not installed |
| App Center… | the software store | the first installed of `snap-store_snap-store.desktop` (Ubuntu App Center) and `org.gnome.Software.desktop`; hidden if neither is installed |
| Sleep | suspend | `SystemActions.getDefault().activateSuspend()` |
| Restart… | GNOME's restart dialog | `activateRestart()` |
| Shut Down… | GNOME's power-off dialog | `activatePowerOff()` |
| Lock Screen | lock | `activateLockScreen()` |
| Log Out *Full Name*… | GNOME's log-out dialog | `activateLogout()` when `canLogout`, else `org.gnome.SessionManager.Logout(0)`; the name from `GLib.get_real_name()` |

- Items the system says are unavailable are hidden: SystemActions' `can*`
  properties. Log Out is shown while `org.gnome.desktop.lockdown
  disable-log-out` is false and the session is not locked or at the
  greeter, whatever `canLogout` says (system-menu-r1 DK-67; the coordinator,
  2026-12-13, pending Brandon's confirmation).
- **Shortcut hints**, in the right-hand column as on macOS, come from cabbie and
  never from a table of our own:
  - For each item with a GNOME shortcut, read its accelerator from GNOME's own
    settings. Lock Screen is `org.gnome.settings-daemon.plugins.media-keys
    screensaver` (`<Super>l` on devpc). Log Out is `... logout`
    (`<Control><Alt>Delete`).
  - Ask cabbie over D-Bus which physical chord produces that accelerator:
    `DisplayChords`, the same call and client the global menu already uses
    (`src/global-menu/chords-bus.ts`, `display-chords.ts`).
  - Show the answer in the menu's chord notation (⌃⌘Q, as the global menu
    draws it). With no answer (cabbie not running, remapping off, no chord
    maps to it), show no hint.
  - Today that gives one hint: **Lock Screen ⌃⌘Q**. cabbie's Ubuntu keymap
    maps Ctrl-Cmd-Q to Super-L. Log Out gets ⇧⌘Q once cabbie's log-out mapping is
    installed (see Related change).
  - Hints are re-read each time the menu opens, so a cabbie config change
    shows without a restart.

### The icon

- A Dock-style prefs group "System menu". Choices:
  - **Skull** (the default; Brandon, 2026-12-13);
  - Ubuntu logo (the icon theme's `distributor-logo-symbolic`);
  - GNOME foot (Adwaita's `start-here-symbolic.svg`, loaded by file: under
    Yaru that icon name is the Ubuntu logo);
  - a file the user picks (SVG or PNG, shown symbolic-sized).
- The skull ships in the extension as `efny-skull-symbolic.svg` and is drawn
  as a symbolic icon, so it takes the bar's text colour (light on a dark bar,
  dark on a light one). St recolours a `-symbolic` SVG including
  `fill="currentColor"` (measured in the headless shell, system-menu-r1), so
  it ships as drawn.
- Sized and padded like the app-menu labels, so the bar's baseline does not
  move.

### Where it sits

- In the left box, in the Activities pill's place: before our app menus
  (`menu-sources`). The pill is hidden through `Main.panel.statusArea.activities`
  (its container hidden) and shown again on disable. That is a public property,
  no `_` member (DK-3); verify it against GNOME 50.1's panel.js before building.
- Opening and closing use the shell's own `PanelMenu.Button` and
  `PopupMenu`, so it looks and acts like the other bar menus, keyboard
  navigation included.

## Settings (schema keys)

| Key | Type | Default |
|---|---|---|
| `system-menu-enabled` | b | true |
| `system-menu-icon` | s | `skull`; else `ubuntu`, `gnome`, or a file path |
| `keys-enabled` | b | true |
| `key-mission-control` | as | `['XF86LaunchA']` |
| `key-launchpad` | as | `['XF86LaunchB']` |

## Out of scope (v1)

- Update badges (Brandon, 2026-12-13).
- Recent Items and Force Quit (Brandon, 2026-12-13).
- "Recent Servers", "Location", "Dock" submenu, "Sleep/Restart" confirmations
  beyond GNOME's own.

## Related change

- cabbie maps ⇧⌘Q to GNOME's log-out shortcut (`Ctrl-Alt-Delete`), as macOS
  does (Brandon, 2026-12-13; cabbie branch `tester/cabbie-logout`). With it
  installed, the menu shows **Log Out ⇧⌘Q** as well as **Lock Screen ⌃⌘Q**,
  with no change here.

## Tests

- Node unit tests for the pure parts:
  - the item list from the facts (what is installed, what the system allows,
  - the hint for each item from a stubbed `DisplayChords` answer, and none
    when it is empty or the call fails;
  - the icon setting resolved to an icon;
  - the Launchpad toggle logic.
- Headless probes:
  - the pill hidden and our button in its place, and back on disable;
  - the menu's items for the probe session;
  - each action wired with the power actions stubbed (never really suspend);
  - the two keybindings registered and doing their job (keys sent through
    the virtual keyboard).
- The usual gates, /var/crash rules (DK-19/DK-56) and ≤ ~300-line files.
