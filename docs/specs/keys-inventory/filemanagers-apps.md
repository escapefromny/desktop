# File managers, per app

Each file manager's own fixes. They all sit ahead of the shared file-manager rules in [filemanagers.md](filemanagers.md). Enter-to-rename state is described in [enter-to-rename.md](enter-to-rename.md). Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Caja

Section: `fm.caja` · Slot: `keymaps/35-filemanagers.toml` · position 1

Context: `{ app = "caja", context = "gui", feature = "finder_mods" }`

Test: `{ app = "caja" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Cmd-O` | `Ctrl-Shift-Enter` | open the selection in a new tab |  |

### COSMIC Files

Section: `fm.cosmic-files` · Slot: `keymaps/35-filemanagers.toml` · position 2

Context: `{ app = "com.system76.cosmicfiles", context = "gui", feature = "finder_mods" }`

Test: `{ app = "com.system76.CosmicFiles" }`

This app switches tabs with Ctrl-Tab rather than Ctrl-PageUp/PageDown.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Option-Enter` | `Space` | open properties | the usual Linux properties chord, redirected to Space |
| `Cmd-I` | `Space` | open properties | COSMIC Files opens properties with Space |
| `Shift-Cmd-Left` | `bind(Ctrl-Shift-Tab)` | previous tab |  |
| `Shift-Cmd-LeftBrace` | `bind(Ctrl-Shift-Tab)` | previous tab |  |
| `Shift-Cmd-Right` | `bind(Ctrl-Tab)` | next tab |  |
| `Shift-Cmd-RightBrace` | `bind(Ctrl-Tab)` | next tab |  |

### Deepin (DDE) File Manager

Section: `fm.dde` · Slot: `keymaps/35-filemanagers.toml` · position 3

Context: `{ app = "dde-file-manager", context = "gui", feature = "finder_mods" }`

Test: `{ app = "dde-file-manager" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Comma` | `ignore` | do nothing | the app has no preferences shortcut |
| `Cmd-I` | `Ctrl-I` | open properties |  |
| `Shift-Cmd-Left` | `bind(Ctrl-Shift-Tab)` | previous tab |  |
| `Shift-Cmd-LeftBrace` | `bind(Ctrl-Shift-Tab)` | previous tab |  |
| `Shift-Cmd-Right` | `bind(Ctrl-Tab)` | next tab |  |
| `Shift-Cmd-RightBrace` | `bind(Ctrl-Tab)` | next tab |  |
| `Cmd-Up` | `Ctrl-Up` | go to the parent folder |  |

### Dolphin before KDE Frameworks 6

Section: `fm.dolphin-pre-kf6` · Slot: `keymaps/35-filemanagers.toml` · position 4

Context: `{ app = "dolphin|org.kde.dolphin", context = "gui", feature = "finder_mods", desktop = "kde", desktop_version = ["3", "4", "5"] }`

Test: `{ app = "dolphin", desktop = "kde", desktop_version = "5" }`

Gated on the KDE major version (`KDE_SESSION_VERSION`) being 3, 4 or 5. It must come before the general Dolphin section, which has the KF6 chord for the same shortcut.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Shift-Cmd-N` | `[F10, set(enter_rename=false)]` | create a new folder and make Enter plain Enter for naming it | F10 is new-folder only before KF6; KF6 gives F10 to the main menu |

### Dolphin dialogs where Enter must stay Enter

Section: `fm.dolphin-dialogs` · Slot: `keymaps/35-filemanagers.toml` · position 5

Context: `{ app = "@dolphin_enter_is_enter", context = "gui", feature = "finder_mods" }`

Test: `{ app = "dolphin", title = "Create New File" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Enter` | `Enter` | confirm the dialog | shadows the Enter-to-rename toggle so dialogs never get F2 |

### Dolphin

Section: `fm.dolphin` · Slot: `keymaps/35-filemanagers.toml` · position 6

Context: `{ app = "dolphin|org.kde.dolphin", context = "gui", feature = "finder_mods" }`

Test: `{ app = "org.kde.dolphin" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-2` | `Ctrl-3` | view as detailed list |  |
| `Cmd-3` | `Ctrl-2` | view as compact list |  |
| `Cmd-Comma` | `Ctrl-Shift-Comma` | open settings |  |
| `Shift-Cmd-N` | `[Ctrl-Shift-N, set(enter_rename=false)]` | create a new folder and make Enter plain Enter for naming it |  |
| `Ctrl-Cmd-O` | `Ctrl-Shift-O` | open in a new window or tab | works once the user binds Ctrl-Shift-O in Dolphin; it has no default |
| `Cmd-R` | `F5` | reload the folder view | browser-style refresh |

### elementary OS Files

Section: `fm.pantheon-files` · Slot: `keymaps/35-filemanagers.toml` · position 7

Context: `{ app = "io.elementary.files", context = "gui", feature = "finder_mods" }`

Test: `{ app = "io.elementary.files" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Comma` | `ignore` | do nothing | the app has no preferences shortcut |
| `Ctrl-Cmd-O` | `Shift-Enter` | open the folder in a new tab |  |

### Krusader

Section: `fm.krusader` · Slot: `keymaps/35-filemanagers.toml` · position 8

Context: `{ app = "org.kde.krusader|krusader", context = "gui", feature = "finder_mods" }`

Test: `{ app = "krusader" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-1` | `ignore` | do nothing | no icon view in Krusader |
| `Cmd-2` | `Alt-Shift-D` | view as detailed list |  |
| `Cmd-3` | `Alt-Shift-B` | view as brief list |  |
| `Cmd-4` | `ignore` | do nothing | no gallery view in Krusader |
| `Cmd-Backspace` | `[Delete, sleep(500), Tab, sleep(500), Enter]` | delete and confirm the dialog | the pauses let the confirmation dialog appear; they are load-bearing |
| `Shift-Cmd-Dot` | `Alt-Dot` | show or hide dot files |  |
| `Shift-Cmd-N` | `[F7, set(enter_rename=false)]` | create a new folder (F7) and make Enter plain Enter |  |

### Nautilus "Create Archive" dialog

Section: `fm.nautilus-archive` · Slot: `keymaps/35-filemanagers.toml` · position 9

Context: `{ app = "org.gnome.nautilus|nautilus", context = "gui", feature = "finder_mods", title = ".*create archive.*" }`

Test: `{ app = "org.gnome.Nautilus", title = "Create Archive" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Enter` | `Enter` | confirm the dialog | keeps Enter from toggling to rename |

### Nautilus (GNOME Files)

Section: `fm.nautilus` · Slot: `keymaps/35-filemanagers.toml` · position 10

Context: `{ app = "org.gnome.nautilus|nautilus", context = "gui", feature = "finder_mods" }`

Test: `{ app = "org.gnome.Nautilus" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-1` | `Ctrl-2` | view as icons |  |
| `Cmd-2` | `Ctrl-1` | view as list |  |
| `Cmd-Comma` | `Ctrl-Comma` | open preferences |  |
| `Cmd-F` | `Ctrl-F` | search | Nautilus search must not flip the Enter-to-rename state |
| `Ctrl-Cmd-O` | `Ctrl-Enter` | open in a new tab |  |

### Nemo

Section: `fm.nemo` · Slot: `keymaps/35-filemanagers.toml` · position 11

Context: `{ app = "nemo", context = "gui", feature = "finder_mods" }`

Test: `{ app = "nemo" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Backspace` | `[Delete, set(enter_rename=false)]` | move to trash and make Enter plain Enter | Nemo asks for confirmation, which Enter must answer |

### PCManFM-Qt as the desktop background window

Section: `fm.pcmanfm-qt-desktop` · Slot: `keymaps/35-filemanagers.toml` · position 12

Context: `{ app = "pcmanfm-qt", context = "gui", feature = "finder_mods", title = "pcmanfm-desktop.*" }`

Test: `{ app = "pcmanfm-qt", title = "pcmanfm-desktop0" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Enter` | `Enter` | open the desktop item | Enter-to-rename makes no sense on the desktop |

### PCManFM-Qt

Section: `fm.pcmanfm-qt` · Slot: `keymaps/35-filemanagers.toml` · position 13

Context: `{ app = "pcmanfm-qt", context = "gui", feature = "finder_mods" }`

Test: `{ app = "pcmanfm-qt" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-1` | `[Alt-V, sleep(100), V, sleep(100), I]` | view as icons | reached through the View menu; the pauses are load-bearing |
| `Cmd-2` | `[Alt-V, sleep(100), V, sleep(100), D]` | view as detailed list | menu macro, as above |
| `Cmd-3` | `[Alt-V, sleep(100), V, sleep(100), C]` | view as compact list | menu macro, as above |
| `Cmd-4` | `[Alt-V, sleep(100), V, sleep(100), T]` | view as thumbnails | menu macro, as above |
| `Cmd-Backspace` | `Delete` | move to trash without a dialog |  |

### PCManFM and PCManFM-Qt

Section: `fm.pcmanfm` · Slot: `keymaps/35-filemanagers.toml` · position 14

Context: `{ app = "pcmanfm|pcmanfm-qt", context = "gui", feature = "finder_mods" }`

Test: `{ app = "pcmanfm" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-2` | `Ctrl-4` | view as detailed list | PCManFM only; PCManFM-Qt is handled earlier |
| `Cmd-Backspace` | `[Delete, Space]` | move to trash, confirming with Space | PCManFM-Qt is handled earlier |
| `Cmd-F` | `Ctrl-F` | search without flipping Enter-to-rename |  |

### Peony-Qt

Section: `fm.peony` · Slot: `keymaps/35-filemanagers.toml` · position 15

Context: `{ app = "peony-qt", context = "gui", feature = "finder_mods" }`

Test: `{ app = "peony-qt" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Comma` | `ignore` | do nothing | the chord does nothing useful in Peony |
| `Cmd-Equal` | `Ctrl-Shift-Equal` | enlarge icons |  |
| `Shift-Cmd-Left` | `bind(Ctrl-Shift-Tab)` | previous tab |  |
| `Shift-Cmd-LeftBrace` | `bind(Ctrl-Shift-Tab)` | previous tab |  |
| `Shift-Cmd-Right` | `bind(Ctrl-Tab)` | next tab |  |
| `Shift-Cmd-RightBrace` | `bind(Ctrl-Tab)` | next tab |  |

### SpaceFM "Find Files" window

Section: `fm.spacefm-find` · Slot: `keymaps/35-filemanagers.toml` · position 16

Context: `{ app = "spacefm", context = "gui", feature = "finder_mods", title = ".*find files.*" }`

Test: `{ app = "SpaceFM", title = "Find Files" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Enter` | `Enter` | run the search | keeps Enter from toggling to rename |
| `Esc` | `Alt-F4` | close the window |  |
| `Cmd-W` | `Alt-F4` | close the window |  |

### SpaceFM

Section: `fm.spacefm` · Slot: `keymaps/35-filemanagers.toml` · position 17

Context: `{ app = "spacefm", context = "gui", feature = "finder_mods" }`

Test: `{ app = "spacefm" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Backspace` | `[Delete, Space]` | move to trash, confirming with Space |  |
| `Cmd-Comma` | `[Alt-V, P]` | open the View menu and pick preferences | opens the menu only; SpaceFM blocks shortcuts while a menu is open |
| `Cmd-F` | `ignore` | do nothing | no direct find shortcut and menu macros do not work in SpaceFM |
| `Shift-Cmd-Left` | `bind(Ctrl-Shift-Tab)` | previous tab |  |
| `Shift-Cmd-LeftBrace` | `bind(Ctrl-Shift-Tab)` | previous tab |  |
| `Shift-Cmd-N` | `[Ctrl-F, set(enter_rename=false)]` | new folder (SpaceFM uses Ctrl-F) and make Enter plain Enter |  |
| `Cmd-PageDown` | `bind(Ctrl-Tab)` | next tab |  |
| `Cmd-PageUp` | `bind(Ctrl-Shift-Tab)` | previous tab |  |
| `Shift-Cmd-Right` | `bind(Ctrl-Tab)` | next tab |  |
| `Shift-Cmd-RightBrace` | `bind(Ctrl-Tab)` | next tab |  |

### Thunar

Section: `fm.thunar` · Slot: `keymaps/35-filemanagers.toml` · position 18

Context: `{ app = "thunar", context = "gui", feature = "finder_mods" }`

Test: `{ app = "thunar" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Comma` | `[Alt-E, E]` | open preferences through the Edit menu |  |
| `Cmd-F` | `Ctrl-F` | search without flipping Enter-to-rename |  |
| `Ctrl-Cmd-O` | `Ctrl-Shift-P` | open in a new tab |  |
