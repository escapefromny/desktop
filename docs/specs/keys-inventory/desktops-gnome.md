# GNOME desktops

GNOME itself (the buildserver desktop) and GNOME on particular distros. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Fedora or AlmaLinux with GNOME (GUI apps only)

Section: `desktops.fedora-gnome.gui-only` · Slot: `keymaps/70-gui-overrides.toml` · position 8

Context: `{ context = "gui", feature = "macos_globals", distro = ["fedora", "almalinux"], desktop = "gnome" }`

Test: `{ app = "org.gnome.Calculator", distro = "fedora", desktop = "gnome" }`

These rows use the Ctrl role, which is physical Ctrl only in GUI apps. Cmd-H and Cmd-Q come from the GNOME section below, as on every GNOME.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Left` | `bind(Super-PageDown)` | previous workspace |  |
| `Ctrl-Cmd-Q` | `Super-L` | lock the screen |  |
| `Shift-Cmd-Q` | `Ctrl-Alt-Delete` | open the log-out dialog | as on macOS; GNOME's `logout` binding (`org.gnome.settings-daemon.plugins.media-keys logout`) defaults to Ctrl-Alt-Delete |
| `Ctrl-Right` | `bind(Super-PageUp)` | next workspace |  |

### GNOME older than 45

Section: `desktops.gnome-pre45` · Slot: `keymaps/70-gui-overrides.toml` · position 26

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "gnome", desktop_version = ["3", "40", "41", "42", "43", "44"] }`

Test: `[{ app = "org.gnome.Calculator", desktop = "gnome", desktop_version = "44" }, { desktop = "gnome", desktop_version = "44", app = "gnome-terminal" }]`

Must stay ahead of the GNOME section. `desktop_version` is the major number from `gnome-shell --version`.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), Super-S]` | open the overview search; re-arms Enter-to-rename | before GNOME 45 the install could not bind Shift-Ctrl-Space |

### GNOME

Section: `desktops.gnome` · Slot: `keymaps/70-gui-overrides.toml` · position 27

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "gnome" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "gnome" }, { desktop = "gnome", app = "gnome-terminal" }]`

The buildserver target desktop. Ubuntu GNOME also gets the Ubuntu section above.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Shift-Cmd-3` | `Shift-Print` | screenshot the whole screen |  |
| `Shift-Cmd-4` | `Print` | screenshot a selected area | GNOME's screenshot UI opens in area selection; Alt-Print would take only the focused window |
| `Shift-Cmd-5` | `Print` | interactive screenshot |  |
| `Cmd-F3` | `Super-D` | show the desktop |  |
| `Cmd-H` | `Ctrl-Alt-Super-H` | hide the app | the EscapeFromNY GNOME Shell extension's `hide-app` binding; without the extension it does nothing. Without this row `gui.all-apps` blocks Cmd-H |
| `Option-Cmd-H` | `Ctrl-Alt-Shift-Super-H` | hide the other apps | the extension's `hide-others` binding; without the extension it does nothing |
| `Cmd-M` | `Super-H` | minimize the window | GNOME's own `minimize` binding |
| `Cmd-Q` | `Ctrl-Alt-Super-Q` | quit the app | the extension's `quit-app` binding; without the extension it does nothing. Browsers keep their own Cmd-Q (`browsers.*` come first) |
| `Cmd-Space` | `[set(enter_rename=true), launcher]` | open the overview; re-arms Enter-to-rename | launcher default is Shift-Ctrl-Space, which the install binds to toggle-overview |

### GNOME (GUI apps only)

Section: `desktops.gnome.gui-only` · Slot: `keymaps/70-gui-overrides.toml` · position 28

Context: `{ context = "gui", feature = "macos_globals", desktop = "gnome" }`

Test: `{ app = "org.gnome.Calculator", desktop = "gnome" }`

Same source rule as the section above; these rows use the Ctrl role, which is physical Ctrl only in GUI apps.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Cmd-F` | `Alt-F10` | toggle maximized |  |
