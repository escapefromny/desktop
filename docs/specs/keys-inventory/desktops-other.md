# Other desktops

Window-manager keys for every other desktop. They port as data; without a focus source they stay inert (keys-defaults.md, Errors and edge cases). Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Budgie

Section: `desktops.budgie` · Slot: `keymaps/70-gui-overrides.toml` · position 18

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "budgie" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "budgie" }, { desktop = "budgie", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-H` | `Super-H` | minimize (hide) the window |  |
| `Cmd-Space` | `[set(enter_rename=true), LeftMeta]` | open the Budgie menu (a Super tap); re-arms Enter-to-rename |  |

### Budgie (GUI apps only)

Section: `desktops.budgie.gui-only` · Slot: `keymaps/70-gui-overrides.toml` · position 19

Context: `{ context = "gui", feature = "macos_globals", desktop = "budgie" }`

Test: `{ app = "org.gnome.Calculator", desktop = "budgie" }`

Same source rule as the section above; these rows use the Ctrl role, which is physical Ctrl only in GUI apps.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Left` | `Ctrl-Alt-Left` | previous workspace |  |
| `Ctrl-Right` | `Ctrl-Alt-Right` | next workspace |  |

### Cinnamon

Section: `desktops.cinnamon` · Slot: `keymaps/70-gui-overrides.toml` · position 20

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "cinnamon" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "cinnamon" }, { desktop = "cinnamon", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), Ctrl-Esc]` | open the menu; re-arms Enter-to-rename | needs the Cinnamon menu applet bound to Ctrl-Esc |

### COSMIC (including Pop!_OS "pop")

Section: `desktops.cosmic` · Slot: `keymaps/70-gui-overrides.toml` · position 21

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = ["cosmic", "pop"] }`

Test: `[{ app = "org.gnome.Calculator", desktop = "cosmic" }, { desktop = "cosmic", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Q` | `Super-Q` | close the window | takes precedence over the Alt-F4 in `gui.all-apps` |
| `Cmd-Space` | `[LeftMeta, set(enter_rename=true)]` | open the launcher (a Super tap); re-arms Enter-to-rename | COSMIC has no way to rebind it |

### COSMIC (including Pop!_OS "pop") (GUI apps only)

Section: `desktops.cosmic.gui-only` · Slot: `keymaps/70-gui-overrides.toml` · position 22

Context: `{ context = "gui", feature = "macos_globals", desktop = ["cosmic", "pop"] }`

Test: `{ app = "org.gnome.Calculator", desktop = "cosmic" }`

Same source rule as the section above; these rows use the Ctrl role, which is physical Ctrl only in GUI apps.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Cmd-F` | `Super-M` | toggle maximized |  |

### Deepin DDE

Section: `desktops.dde` · Slot: `keymaps/70-gui-overrides.toml` · position 23

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "dde" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "dde" }, { desktop = "dde", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), LeftMeta]` | open the launcher (a Super tap); re-arms Enter-to-rename |  |

### Deepin

Section: `desktops.deepin` · Slot: `keymaps/70-gui-overrides.toml` · position 24

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "deepin" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "deepin" }, { desktop = "deepin", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-H` | `Super-N` | minimize (hide) the window |  |
| `Option-Cmd-Space` | `Super-E` | open the file manager |  |

### Enlightenment

Section: `desktops.enlightenment` · Slot: `keymaps/70-gui-overrides.toml` · position 25

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "enlightenment" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "enlightenment" }, { desktop = "enlightenment", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Q` | `Ctrl-Alt-X` | close the window |  |
| `Cmd-Space` | `[set(enter_rename=true), Ctrl-Alt-Space]` | open the main menu; re-arms Enter-to-rename |  |

### Hyprland

Section: `desktops.hyprland` · Slot: `keymaps/70-gui-overrides.toml` · position 29

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "hyprland" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "hyprland" }, { desktop = "hyprland", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[Super-D, set(enter_rename=true)]` | open the desktop launcher; re-arms Enter-to-rename |  |

### IceWM

Section: `desktops.icewm` · Slot: `keymaps/70-gui-overrides.toml` · position 30

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "icewm" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "icewm" }, { desktop = "icewm", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), LeftMeta]` | open the start menu (a Super tap); re-arms Enter-to-rename | needs Win95Keys enabled in IceWM |

### KDE Plasma

Section: `desktops.kde` · Slot: `keymaps/70-gui-overrides.toml` · position 31

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "kde" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "kde" }, { desktop = "kde", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Shift-Cmd-3` | `Shift-Print` | screenshot the whole screen |  |
| `Shift-Cmd-4` | `Shift-Super-Print` | screenshot a rectangular region | Spectacle's default region capture (Meta+Shift+Print) |
| `Shift-Cmd-5` | `Print` | interactive screenshot |  |
| `Cmd-F3` | `Super-D` | show the desktop |  |
| `Cmd-H` | `Super-PageDown` | minimize (hide) the window | Shadowed under test 2 by `terminals.kde`. |
| `Cmd-Space` | `[set(enter_rename=true), Alt-Space]` | open KRunner; re-arms Enter-to-rename |  |

### KDE Plasma (GUI apps only)

Section: `desktops.kde.gui-only` · Slot: `keymaps/70-gui-overrides.toml` · position 32

Context: `{ context = "gui", feature = "macos_globals", desktop = "kde" }`

Test: `{ app = "org.gnome.Calculator", desktop = "kde" }`

Same source rule as the section above; these rows use the Ctrl role, which is physical Ctrl only in GUI apps.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Cmd-F` | `Super-PageUp` | toggle maximized | Plasma 6 moved this to Meta-PageUp |
| `Ctrl-Left` | `Ctrl-Super-Left` | workspace to the left |  |
| `Ctrl-Right` | `Ctrl-Super-Right` | workspace to the right |  |
| `Ctrl-Space` | `bind(Alt-Super-L)` | switch to the last-used keyboard layout |  |
| `Ctrl-Shift-Space` | `bind(Alt-Super-K)` | next keyboard layout |  |

### Miracle WM

Section: `desktops.miracle-wm` · Slot: `keymaps/70-gui-overrides.toml` · position 35

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "miracle-wm" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "miracle-wm" }, { desktop = "miracle-wm", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[Super-D, set(enter_rename=true)]` | open the desktop launcher; re-arms Enter-to-rename |  |

### NebiDE

Section: `desktops.nebide` · Slot: `keymaps/70-gui-overrides.toml` · position 36

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "nebide" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "nebide" }, { desktop = "nebide", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), LeftMeta]` | open the launcher (a Super tap); re-arms Enter-to-rename |  |

### elementary OS (Pantheon)

Section: `desktops.pantheon` · Slot: `keymaps/70-gui-overrides.toml` · position 37

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "pantheon" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "pantheon" }, { desktop = "pantheon", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-F3` | `Super-D` | show the desktop |  |
| `Cmd-Space` | `[set(enter_rename=true), Alt-F2]` | open the applications menu; re-arms Enter-to-rename | elementary OS 8 chord |

### elementary OS (Pantheon) (GUI apps only)

Section: `desktops.pantheon.gui-only` · Slot: `keymaps/70-gui-overrides.toml` · position 38

Context: `{ context = "gui", feature = "macos_globals", desktop = "pantheon" }`

Test: `{ app = "org.gnome.Calculator", desktop = "pantheon" }`

Same source rule as the section above; these rows use the Ctrl role, which is physical Ctrl only in GUI apps.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Cmd-F` | `Super-Up` | maximize the window |  |

### sway

Section: `desktops.sway` · Slot: `keymaps/70-gui-overrides.toml` · position 39

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "sway" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "sway" }, { desktop = "sway", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Q` | `Ctrl-Q` | quit the app | takes precedence over the Alt-F4 in `gui.all-apps`; Shadowed under test 2 by `terminals.sway`. |
| `Cmd-Space` | `[set(enter_rename=true), Super-D]` | open the desktop launcher; re-arms Enter-to-rename |  |

### Trinity

Section: `desktops.trinity` · Slot: `keymaps/70-gui-overrides.toml` · position 40

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "trinity" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "trinity" }, { desktop = "trinity", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), LeftMeta]` | open the menu (a Super tap); re-arms Enter-to-rename |  |

### Unity

Section: `desktops.unity` · Slot: `keymaps/70-gui-overrides.toml` · position 41

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "unity" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "unity" }, { desktop = "unity", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Space` | `[set(enter_rename=true), LeftMeta]` | open the Dash (a Super tap); re-arms Enter-to-rename |  |

### Xfce

Section: `desktops.xfce` · Slot: `keymaps/70-gui-overrides.toml` · position 43

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", desktop = "xfce" }`

Test: `[{ app = "org.gnome.Calculator", desktop = "xfce" }, { desktop = "xfce", app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Shift-Cmd-3` | `Print` | screenshot the whole screen |  |
| `Shift-Cmd-4` | `Alt-Print` | screenshot a window |  |
| `Shift-Cmd-5` | `Shift-Print` | interactive screenshot |  |
| `Cmd-F3` | `Ctrl-Alt-D` | show the desktop |  |
| `Cmd-Grave` | `bind(Super-Tab)` | next window of the same app | Shadowed under test 2 by `terminals.xfce`. |
| `Shift-Cmd-Grave` | `bind(Shift-Super-Tab)` | previous window of the same app | Shadowed under test 2 by `terminals.xfce`. |
| `Cmd-H` | `Alt-F9` | minimize (hide) the window |  |
| `Cmd-Space` | `[set(enter_rename=true), Ctrl-Esc]` | open the applications menu; re-arms Enter-to-rename |  |
