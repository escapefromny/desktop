# Plan: macOS window buttons

Status: approved (Brandon, 2026-12-10)
Owner: Brandon Sneed
Base: extension `tester/menu-sources-4` @ eca928e (the line running on
devpc), meta repo `master` @ 2af5e00
Date: 2026-12-10

## Objective

GTK apps get window buttons that look and behave like a real Mac's traffic
lights, and the EscapeFromNY extension turns them on and off. GTK3 and GTK4
(libadwaita included) are required. Flatpak apps are in scope; Snap apps are
in scope if the spike shows it can be done cleanly.

## Why

- EscapeFromNY is a Mac-feel desktop; the window buttons are the most visible
  piece left that is still GNOME's.
- A third-party take (walid-rouibah/GnoDots, MIT, `install.sh`) was reviewed
  as reference only. Its selectors are sound; its install is not: it
  overwrites `~/.config/gtk-{3,4}.0/gtk.css`, its uninstall deletes those
  files, it resets `button-layout` to GNOME's default instead of the user's
  value, and its look is not a Mac's (pill trough, per-button glyph, hover
  scaling). We write our own CSS and glyphs; nothing is copied from it.

## The look (target: macOS 15 Sequoia)

- Order close, minimize, zoom, on the left: `button-layout`
  `close,minimize,maximize:`.
- 12 px circles, 20 px center to center (8 px gaps), no trough, no pill, no
  hover scaling.
- Fill and a thin darker ring per button. Starting values, to be checked
  against Brandon's Mac screenshots (L-items): close `#FF5F57` / ring
  `#E2463F`, minimize `#FEBC2E` / `#E1A116`, zoom `#28C840` / `#12AC28`.
- Glyphs (×, −, and the two diagonal zoom triangles) are hidden until the
  pointer is over the group; then all three show at once. Glyph colour is a
  dark tint of the button (about 50% black), drawn as our own SVGs.
- Press darkens the pressed button (about 15%). No size change.
- Unfocused window (`:backdrop`): flat grey circles with no glyphs, separate
  values for light and dark styles; hovering the group restores colour and
  glyphs, as on a Mac.
- Light and dark styles both look right.
- GTK4: style `windowcontrols > button > image` so the hit target stays the
  button's full size. GTK3: `headerbar button.titlebutton` and
  `.titlebar button.titlebutton`.

## Install model (the rules that make it safe)

- Our files live in `~/.config/gtk-4.0/escapefromny/` and
  `~/.config/gtk-3.0/escapefromny/` (`window-buttons.css`, glyph SVGs).
- We never own the user's `gtk.css`. Enabling adds exactly one line at the
  top: `@import url("escapefromny/window-buttons.css"); /* escapefromny:window-buttons */`
  (imports must come before rules). The file is created if missing.
  Disabling removes exactly that line and nothing else; if we created the
  file and it is now empty, we delete it. All other bytes are preserved,
  including line endings and a missing trailing newline.
- Writes are atomic (temp file beside, then rename). A `gtk.css` that is a
  symlink is edited at its target, never replaced by a regular file.
- `button-layout`: on enable, save the current value, then set
  `close,minimize,maximize:`. On disable, restore the saved value only if
  the current value is still the one we set (the user may have changed it
  since); otherwise leave it.
- What we changed outside our own files (layout saved, Flatpak entries
  added, Snap dirs written) is recorded in
  `~/.local/state/escapefromny/window-buttons.json` so disable undoes
  exactly that and nothing else.
- Lifecycle: apply and remove happen only when the setting changes, plus an
  idempotent reconcile when the extension enables with the setting on.
  `disable()` does nothing to the buttons: GNOME Shell disables extensions
  on the lock screen and at logout, and the buttons must not flicker off.
- Uninstalling EscapeFromNY must clean up: a standalone reset (no shell
  needed) that the uninstall path runs.

## Work items

### P0: spikes (headless on devpc, before the dependent items)

- P0.1 Group hover. Does `windowcontrols:hover > button > image` match in
  GTK4 when the pointer is over any one button? What is the GTK3 equivalent
  (is there a container under `headerbar` that gets `:hover` without
  matching the whole headerbar)? If GTK3 can't do group hover, fall back to
  per-button glyphs in GTK3 only and record it.
- P0.2 Reload. Does a running GTK3/GTK4 app pick up a changed `gtk.css`
  without a restart? If not, is there a clean trigger (for example a
  `gtk-theme` change seen through the settings portal) and what does it cost
  (flicker, other side effects)? Outcome decides D6.
- P0.3 X11 frames. On GNOME 50, do frames Mutter draws for X11 apps
  (`mutter-x11-frames`) read the user's GTK4 CSS?
- P0.4 Flatpak. With a global user override granting
  `xdg-config/gtk-3.0:ro` and `xdg-config/gtk-4.0:ro`, do GTK3 and GTK4
  Flatpak apps load the user `gtk.css` and resolve its relative `@import`
  and `url()`s? devpc has no Flatpak apps installed; see Blocked below.
- P0.5 Snap. Where does a confined GTK snap read user GTK CSS from (expected
  `~/snap/<name>/current/.config/gtk-{3,4}.0/`)? Does it survive a snap
  refresh? Is there a way to detect which snaps use GTK? devpc's installed
  snaps are not GTK apps; see Blocked below.

### Build

- W1 Settings and prefs. Schema key `window-buttons-enabled` (b, default
  false). A "Mac Window Buttons" `Adw.SwitchRow` in prefs' Features group,
  next to Global Menu / Rounded Corners / Mac keys.
- W2 CSS and glyphs. GTK4 and GTK3 stylesheets and the three glyph SVGs, per
  "The look" and P0.1. Shipped in the extension's resources; installed by
  W3.
- W3 Apply/remove core. Pure functions for the `gtk.css` line insert/remove,
  the layout save/restore decision and the state record, with a thin Gio
  layer for IO. Reconcile on extension enable and on setting change.
- W4 Flatpak. Edit `~/.local/share/flatpak/overrides/global` (`[Context]`
  `filesystems`) as text or with GLib.KeyFile, adding only the entries that
  are missing and recording which; disable removes only recorded entries
  and leaves every other key, group and comment as it was. Skip cleanly
  when Flatpak is not installed.
- W5 Snap. Only if P0.5 says it is feasible: write our CSS dir and the
  import line into each GTK snap's config dir, record them, rescan on
  reconcile. If not feasible, document Snap as unsupported and why.
- W6 Reload. Per P0.2: either the clean trigger, or document that open apps
  pick the change up on restart and say so in the prefs row subtitle.
- W7 Uninstall reset. A reset entry point that does W3/W4/W5's remove
  without GNOME Shell, wired into the uninstall path.

### Live test (Brandon, after he installs the build)

- L1 Compare against Mac screenshots (light and dark, focused and
  unfocused, hovered, pressed). Values in "The look" get corrected from
  these.
- L2 Toggle on/off with an existing hand-written `gtk.css`: his lines
  untouched, layout restored.
- L3 Lock and unlock the screen with it on: no flicker, nothing removed.
- L4 Nautilus, Text Editor, Ptyxis (GTK4/libadwaita), a GTK3 app, an X11
  app, and Flatpak/Snap apps once installed.

## Code and tests

- TypeScript in the extension, `src/window-buttons/`, files under about 300
  lines. This lives in the extension, not snake: it is file and GSettings
  work with no GNOME Shell API, so it does not suffer from shell rewrites,
  and keeping it out of snake avoids coupling to the unmerged menu-sources
  daemon branches.
- Exhaustive node unit tests for every pure function, edge and error paths
  included: empty, missing, symlinked, CRLF and no-trailing-newline
  `gtk.css`; an import line already present; the user changed the layout
  while we were on; overrides file missing, with other groups, with our
  entries already granted by the user; state file missing or corrupt.
- Anything that writes `~/.config` in a test uses a scratch HOME. Nothing
  touches Brandon's real config, GSettings or desktop.

## Out of scope

- Qt, Electron, Firefox and Chromium (they draw their own title bars), and
  Wayland apps without client-side decorations (Mutter draws no frames for
  them).
- Per-app opt-out, other button styles, button size settings.

## Blocked on Brandon

- B1 P0.4 and P0.5 need a GTK4 and a GTK3 Flatpak app and a GTK snap on a
  machine the loop may install software on. Until then W4 is built and unit
  tested from documented Flatpak behaviour, live check deferred to L4, and
  W5 waits.
