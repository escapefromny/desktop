# Terminals, per desktop and distro

Window-manager keys that terminals need because physical Ctrl is a real Ctrl there. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Terminals on Fedora or AlmaLinux with GNOME

Section: `terminals.fedora-gnome` · Slot: `keymaps/60-terminals.toml` · position 16

Context: `{ context = "terminal", feature = "terminal_ergo", app = "@terminals", distro = ["fedora", "almalinux"], desktop = "gnome" }`

Test: `{ app = "gnome-terminal", distro = "fedora", desktop = "gnome" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-H` | `Super-H` | minimize (hide) the window |  |

### Terminals on Pop!_OS

Section: `terminals.pop` · Slot: `keymaps/60-terminals.toml` · position 17

Context: `{ context = "terminal", feature = "terminal_ergo", app = "@terminals", distro = "pop" }`

Test: `{ app = "gnome-terminal", distro = "pop" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Left` | `bind(Ctrl-Super-Down)` | previous workspace |  |
| `Ctrl-Right` | `bind(Ctrl-Super-Up)` | next workspace |  |

### Terminals on Ubuntu or Fedora with GNOME

Section: `terminals.ubuntu-fedora-gnome` · Slot: `keymaps/60-terminals.toml` · position 18

Context: `{ context = "terminal", feature = "terminal_ergo", app = "@terminals", distro = ["ubuntu", "fedora"], desktop = "gnome" }`

Test: `{ app = "gnome-terminal", distro = "ubuntu", desktop = "gnome" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Left` | `bind(Super-PageDown)` | previous workspace |  |
| `Ctrl-Cmd-Q` | `Super-L` | lock the screen |  |
| `Shift-Cmd-Q` | `Ctrl-Alt-Delete` | open the log-out dialog | as on macOS; GNOME's `logout` binding (`org.gnome.settings-daemon.plugins.media-keys logout`) defaults to Ctrl-Alt-Delete |
| `Ctrl-Right` | `bind(Super-PageUp)` | next workspace |  |

### Terminals on Budgie

Section: `terminals.budgie` · Slot: `keymaps/60-terminals.toml` · position 19

Context: `{ context = "terminal", feature = "terminal_ergo", app = "@terminals", desktop = "budgie" }`

Test: `{ app = "gnome-terminal", desktop = "budgie" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Left` | `bind(Ctrl-Alt-Left)` | previous workspace |  |
| `Ctrl-Right` | `bind(Ctrl-Alt-Right)` | next workspace |  |

### Terminals on COSMIC (including Pop!_OS "pop")

Section: `terminals.cosmic` · Slot: `keymaps/60-terminals.toml` · position 20

Context: `{ context = "terminal", feature = "terminal_ergo", app = "@terminals", desktop = ["cosmic", "pop"] }`

Test: `{ app = "gnome-terminal", desktop = "cosmic" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Cmd-F` | `Super-M` | toggle maximized |  |

### Terminals on GNOME

Section: `terminals.gnome` · Slot: `keymaps/60-terminals.toml` · position 21

Context: `{ context = "terminal", feature = "terminal_ergo", app = "@terminals", desktop = "gnome" }`

Test: `{ app = "gnome-terminal", desktop = "gnome" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Space` | `bind(Super-Space)` | next input source | physical Ctrl-Space reaches GNOME's Super-Space |
| `Ctrl-Shift-Space` | `bind(Shift-Super-Space)` | previous input source |  |

### Terminals on KDE Plasma

Section: `terminals.kde` · Slot: `keymaps/60-terminals.toml` · position 22

Context: `{ context = "terminal", feature = "terminal_ergo", app = "@terminals", desktop = "kde" }`

Test: `{ app = "gnome-terminal", desktop = "kde" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Cmd-F` | `Super-PageUp` | toggle maximized | Plasma 6 moved maximize to Meta-PageUp |
| `Cmd-H` | `Super-PageDown` | minimize the window |  |
| `Ctrl-Left` | `Ctrl-Super-Left` | workspace to the left |  |
| `Ctrl-Right` | `Ctrl-Super-Right` | workspace to the right |  |
| `Ctrl-Space` | `bind(Alt-Super-L)` | switch to the last-used keyboard layout |  |
| `Ctrl-Shift-Space` | `bind(Alt-Super-K)` | next keyboard layout |  |

### Terminals on elementary OS (Pantheon)

Section: `terminals.pantheon` · Slot: `keymaps/60-terminals.toml` · position 23

Context: `{ context = "terminal", feature = "terminal_ergo", app = "@terminals", desktop = "pantheon" }`

Test: `{ app = "gnome-terminal", desktop = "pantheon" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Left` | `bind(Super-Left)` | previous workspace |  |
| `Ctrl-Right` | `bind(Super-Right)` | next workspace |  |

### Terminals on sway

Section: `terminals.sway` · Slot: `keymaps/60-terminals.toml` · position 24

Context: `{ context = "terminal", feature = "terminal_ergo", app = "@terminals", desktop = "sway" }`

Test: `{ app = "gnome-terminal", desktop = "sway" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Q` | `Ctrl-Shift-Q` | close the terminal window | shadows the sway GUI rule |

### Terminals on Xfce

Section: `terminals.xfce` · Slot: `keymaps/60-terminals.toml` · position 25

Context: `{ context = "terminal", feature = "terminal_ergo", app = "@terminals", desktop = "xfce" }`

Test: `{ app = "gnome-terminal", desktop = "xfce" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Grave` | `bind(Super-Tab)` | next window of the same app |  |
| `Shift-Cmd-Grave` | `bind(Shift-Super-Tab)` | previous window of the same app |  |
| `Ctrl-Left` | `bind(Ctrl-Alt-End)` | previous workspace |  |
| `Ctrl-Right` | `bind(Ctrl-Alt-Home)` | next workspace |  |
