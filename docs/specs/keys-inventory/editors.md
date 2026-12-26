# Other text editors

Kate, xed, KWrite and GNOME Text Editor. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Kate

Section: `editors.kate` · Slot: `keymaps/45-editors.toml` · position 11

Context: `{ app = "org.kde.kate", context = "gui", feature = "macos_globals" }`

Test: `{ app = "org.kde.kate" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Comma` | `Ctrl-Shift-Comma` | open settings |  |
| `Ctrl-G` | `Ctrl-G` | go to line |  |
| `Cmd-G` | `F3` | find next |  |

### xed (Linux Mint)

Section: `editors.xed` · Slot: `keymaps/45-editors.toml` · position 12

Context: `{ app = "xed", context = "gui", feature = "macos_globals" }`

Test: `{ app = "xed" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-T` | `Ctrl-N` | new document tab |  |

### KWrite "Close Document" prompt

Section: `editors.kwrite-close` · Slot: `keymaps/45-editors.toml` · position 13

Context: `{ app = "kwrite|org.kde.kwrite", context = "gui", feature = "macos_globals", title = "close document.*kwrite" }`

Test: `{ app = "org.kde.kwrite", title = "Close Document — KWrite" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-D` | `Alt-D` | discard (Don't Save) |  |
| `Cmd-S` | `Alt-S` | save |  |

### KWrite

Section: `editors.kwrite` · Slot: `keymaps/45-editors.toml` · position 14

Context: `{ app = "kwrite|org.kde.kwrite", context = "gui", feature = "macos_globals" }`

Test: `{ app = "org.kde.kwrite" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Backspace` | `Ctrl-K` | delete the line |  |
| `Cmd-Comma` | `Ctrl-Shift-Comma` | open settings |  |
| `Ctrl-G` | `Ctrl-G` | go to line |  |
| `Cmd-G` | `F3` | find next |  |
| `Shift-Cmd-G` | `Shift-F3` | find previous |  |
| `Cmd-T` | `Ctrl-N` | new document tab |  |

### GNOME Text Editor

Section: `editors.gnome-text-editor` · Slot: `keymaps/45-editors.toml` · position 15

Context: `{ app = "gnome-text-editor|org.gnome.texteditor", context = "gui", feature = "macos_globals" }`

Test: `{ app = "org.gnome.TextEditor" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Option-Cmd-F` | `Ctrl-H` | find and replace |  |
| `Cmd-Slash` | `ignore` | do nothing | Ctrl-/ is select-all here, which would surprise a Mac user |
