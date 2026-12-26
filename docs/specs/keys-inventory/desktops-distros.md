# Desktops on particular distros

Distro-gated window-manager keys, for desktops other than GNOME. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### AlmaLinux, RHEL or Rocky with Xfce

Section: `desktops.alma-rocky-xfce` · Slot: `keymaps/70-gui-overrides.toml` · position 5

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", distro = ["almalinux", "rhel", "rocky"], desktop = "xfce" }`

Test: `[{ app = "org.gnome.Calculator", distro = "rocky", desktop = "xfce" }, { distro = "rocky", desktop = "xfce", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), Alt-F3]` | open the app finder; re-arms Enter-to-rename |  |

### Debian with Xfce

Section: `desktops.debian-xfce` · Slot: `keymaps/70-gui-overrides.toml` · position 6

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", distro = "debian", desktop = "xfce" }`

Test: `[{ app = "org.gnome.Calculator", distro = "debian", desktop = "xfce" }, { distro = "debian", desktop = "xfce", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), Alt-F1]` | open the desktop launcher; re-arms Enter-to-rename |  |

### Manjaro with Xfce

Section: `desktops.manjaro-xfce` · Slot: `keymaps/70-gui-overrides.toml` · position 10

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", distro = "manjaro", desktop = "xfce" }`

Test: `[{ app = "org.gnome.Calculator", distro = "manjaro", desktop = "xfce" }, { distro = "manjaro", desktop = "xfce", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), Alt-F1]` | open the Whisker menu; re-arms Enter-to-rename |  |

### Manjaro (any desktop) (GUI apps only)

Section: `desktops.manjaro.gui-only` · Slot: `keymaps/70-gui-overrides.toml` · position 11

Context: `{ context = "gui", feature = "macos_globals", distro = "manjaro" }`

Test: `{ app = "org.gnome.Calculator", distro = "manjaro" }`

Same source rule as the section above; these rows use the Ctrl role, which is physical Ctrl only in GUI apps.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Cmd-F` | `Super-PageUp` | maximize the window |  |

### Linux Mint with Xfce

Section: `desktops.mint-xfce` · Slot: `keymaps/70-gui-overrides.toml` · position 12

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", distro = "mint", desktop = "xfce" }`

Test: `[{ app = "org.gnome.Calculator", distro = "mint", desktop = "xfce" }, { distro = "mint", desktop = "xfce", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), Super-Space]` | open the desktop launcher; re-arms Enter-to-rename |  |

### KDE neon

Section: `desktops.neon` · Slot: `keymaps/70-gui-overrides.toml` · position 13

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", distro = "neon" }`

Test: `[{ app = "org.gnome.Calculator", distro = "neon" }, { distro = "neon", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-H` | `Super-PageDown` | minimize (hide) the window |  |

### KDE neon (GUI apps only)

Section: `desktops.neon.gui-only` · Slot: `keymaps/70-gui-overrides.toml` · position 14

Context: `{ context = "gui", feature = "macos_globals", distro = "neon" }`

Test: `{ app = "org.gnome.Calculator", distro = "neon" }`

Same source rule as the section above; these rows use the Ctrl role, which is physical Ctrl only in GUI apps.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Cmd-F` | `Super-PageUp` | toggle maximized |  |

### Pop!_OS

Section: `desktops.pop` · Slot: `keymaps/70-gui-overrides.toml` · position 15

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", distro = "pop" }`

Test: `[{ app = "org.gnome.Calculator", distro = "pop" }, { distro = "pop", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-H` | `Super-H` | minimize (hide) the window |  |
| `Cmd-Q` | `Super-Q` | close the app window |  |
| `Cmd-Space` | `[set(enter_rename=true), Super-Slash]` | open "launch and switch applications"; re-arms Enter-to-rename |  |

### Pop!_OS (GUI apps only)

Section: `desktops.pop.gui-only` · Slot: `keymaps/70-gui-overrides.toml` · position 16

Context: `{ context = "gui", feature = "macos_globals", distro = "pop" }`

Test: `{ app = "org.gnome.Calculator", distro = "pop" }`

Same source rule as the section above; these rows use the Ctrl role, which is physical Ctrl only in GUI apps.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Left` | `bind(Ctrl-Super-Down)` | previous workspace |  |
| `Ctrl-Right` | `bind(Ctrl-Super-Up)` | next workspace |  |

### Ubuntu (any desktop) (GUI apps only)

Section: `desktops.ubuntu.gui-only` · Slot: `keymaps/70-gui-overrides.toml` · position 17

Context: `{ context = "gui", feature = "macos_globals", distro = "ubuntu" }`

Test: `{ app = "org.gnome.Calculator", distro = "ubuntu" }`

Same source rule as the section above; these rows use the Ctrl role, which is physical Ctrl only in GUI apps.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Left` | `bind(Super-PageDown)` | previous workspace |  |
| `Ctrl-Cmd-Q` | `Super-L` | lock the screen |  |
| `Shift-Cmd-Q` | `Ctrl-Alt-Delete` | open the log-out dialog | as on macOS; GNOME's `logout` binding (`org.gnome.settings-daemon.plugins.media-keys logout`) defaults to Ctrl-Alt-Delete |
| `Ctrl-Right` | `bind(Super-PageUp)` | next workspace |  |

### Linux Mint with MATE

Section: `desktops.mate-mint` · Slot: `keymaps/70-gui-overrides.toml` · position 33

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "mate", distro = "mint" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "mate", distro = "mint" }, { desktop = "mate", distro = "mint", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), Alt-Space]` | open the Mint menu; re-arms Enter-to-rename | needs the menu applet bound to Alt-Space |

### Ubuntu with MATE

Section: `desktops.mate-ubuntu` · Slot: `keymaps/70-gui-overrides.toml` · position 34

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "mate", distro = "ubuntu" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "mate", distro = "ubuntu" }, { desktop = "mate", distro = "ubuntu", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), LeftMeta]` | open the Brisk menu (a Super tap); re-arms Enter-to-rename |  |

### Zorin OS with Xfce

Section: `desktops.zorin-xfce` · Slot: `keymaps/70-gui-overrides.toml` · position 42

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "xfce", distro = "zorin" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "xfce", distro = "zorin" }, { desktop = "xfce", distro = "zorin", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), Alt-Pause]` | open "launch and switch applications"; re-arms Enter-to-rename |  |
