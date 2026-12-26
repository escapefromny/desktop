# VS Code and its forks

Keyboard-type fixes, the optional Sublime keys, then the main table. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### VS Code with Sublime keys, Chromebook and IBM keyboards

Section: `editors.vscode-sublime-cbk` · Slot: `keymaps/45-editors.toml` · position 3

Context: `{ app = "@vscodes", context = "gui", feature = "vscode_shortcuts", setting = { sublime_in_vscode = true }, kbtype = ["chromebook", "ibm"] }`

Test: `{ app = "code", kbtype = "ibm", setting = { sublime_in_vscode = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Option-Cmd-G` | `Ctrl-F2` | select all occurrences (Sublime find_all_under) | also fires for a role-less Ctrl; Also matches a Ctrl with no role (gaps.md G3). |

### VS Code with Sublime keys, Apple and Windows keyboards

Section: `editors.vscode-sublime` · Slot: `keymaps/45-editors.toml` · position 4

Context: `{ app = "@vscodes", context = "gui", feature = "vscode_shortcuts", setting = { sublime_in_vscode = true }, kbtype = ["apple", "windows"] }`

Test: `{ app = "code", setting = { sublime_in_vscode = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Cmd-G` | `Ctrl-F2` | select all occurrences (Sublime find_all_under) | also fires for a role-less Ctrl; Also matches a Ctrl with no role (gaps.md G3). |

### VS Code real Ctrl keys, Chromebook and IBM keyboards

Section: `editors.vscode-ctrl-cbk` · Slot: `keymaps/45-editors.toml` · position 5

Context: `{ app = "@vscodes", context = "gui", feature = "vscode_shortcuts", kbtype = ["chromebook", "ibm"] }`

Test: `{ app = "code", kbtype = "ibm", features_off = ["level3_left_alt"] }`

On these keyboards the key in the Mac Control position is the Option role.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Option-C` | `Ctrl-C` | send a real Ctrl-C (SIGINT in the built-in terminal) | With every feature on (the default), `level3.left-option` takes this combo first. |
| `Option-X` | `Ctrl-X` | send a real Ctrl-X (exit nano) | With every feature on (the default), `level3.left-option` takes this combo first. |

### VS Code real Ctrl keys, Apple and Windows keyboards

Section: `editors.vscode-ctrl` · Slot: `keymaps/45-editors.toml` · position 6

Context: `{ app = "@vscodes", context = "gui", feature = "vscode_shortcuts", kbtype = ["apple", "windows"] }`

Test: `{ app = "code" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-C` | `Ctrl-C` | send a real Ctrl-C (SIGINT in the built-in terminal) | physical Ctrl is Super in GUI apps |
| `Ctrl-X` | `Ctrl-X` | send a real Ctrl-X (exit nano) | as above |

### VS Code, Code - OSS, Cursor and VSCodium

Section: `editors.vscode` · Slot: `keymaps/45-editors.toml` · position 7

Context: `{ app = "@vscodes", context = "gui", feature = "vscode_shortcuts" }`

Test: `{ app = "code" }`

The suspend timeout for this group is 1 s (see roles-and-modmaps.md).

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Backspace` | `[Shift-Home, Delete]` | delete to the start of the line | select then Delete, which VS Code handles |
| `Shift-Option-Backspace` | `Alt-Shift-Backspace` | delete word part left | shadow; the user binds it in VS Code |
| `Cmd-C` | `Ctrl-Insert` | copy, also inside the built-in terminal | Ctrl-C would be SIGINT in the terminal panel |
| `Option-Cmd-C` | `Alt-C` | find: toggle match case |  |
| `Cmd-Delete` | `[Shift-End, Delete]` | delete to the end of the line |  |
| `Shift-Option-Delete` | `Alt-Shift-Delete` | delete word part right | shadow; the user binds it in VS Code |
| `Cmd-Dot` | `Ctrl-Dot` | Quick Fix | shadows the global Cmd-Dot = Escape |
| `Option-Cmd-Down` | `Alt-Shift-Down` | add a cursor below |  |
| `Option-Cmd-E` | `Ctrl-Shift-H` | replace next |  |
| `Cmd-Enter` | `Ctrl-Alt-Enter` | replace all |  |
| `Option-Cmd-F` | `Ctrl-H` | replace | Cmd-H stays blocked (`gui.all-apps`) |
| `F3` | `ignore` | do nothing | Linux find-next is moved to Cmd-G |
| `Shift-F3` | `ignore` | do nothing | Linux find-previous is moved to Shift-Cmd-G |
| `Ctrl-G` | `Ctrl-G` | go to line |  |
| `Cmd-G` | `F3` | find next |  |
| `Ctrl-Shift-G` | `Ctrl-Shift-G` | show source control |  |
| `Shift-Cmd-G` | `Shift-F3` | find previous |  |
| `Ctrl-Grave` | `Ctrl-Grave` | toggle the terminal |  |
| `Ctrl-Shift-Grave` | `Ctrl-Shift-Grave` | new terminal |  |
| `Shift-Cmd-H` | `ignore` | do nothing | blocks Linux replace-next on this chord |
| `Option-Cmd-L` | `Alt-L` | find: toggle in selection |  |
| `Option-Left` | `[Alt-F19, Ctrl-Left]` | move one word left | the Alt-F19 tap stops Electron focusing its menu bar |
| `Ctrl-Shift-Left` | `Alt-Shift-Left` | shrink selection |  |
| `Shift-Option-Left` | `[Alt-F19, Ctrl-Shift-Left]` | select one word left | as above |
| `Option-Cmd-Left` | `Ctrl-PageUp` | previous editor | also fires for a role-less Ctrl; Also matches a Ctrl with no role (gaps.md G3). |
| `Ctrl-Shift-Cmd-Left` | `Alt-Shift-Left` | shrink selection |  |
| `Shift-Cmd-LeftBrace` | `Ctrl-PageUp` | previous editor |  |
| `Option-Cmd-P` | `Alt-P` | replace: toggle preserve case |  |
| `Option-Cmd-R` | `Alt-R` | find: toggle regex |  |
| `Option-Right` | `[Alt-F19, Ctrl-Right]` | move one word right | as above |
| `Ctrl-Shift-Right` | `Alt-Shift-Right` | expand selection |  |
| `Shift-Option-Right` | `[Alt-F19, Ctrl-Shift-Right]` | select one word right | as above |
| `Option-Cmd-Right` | `Ctrl-PageDown` | next editor | also fires for a role-less Ctrl; Also matches a Ctrl with no role (gaps.md G3). |
| `Ctrl-Shift-Cmd-Right` | `Alt-Shift-Right` | expand selection |  |
| `Shift-Cmd-RightBrace` | `Ctrl-PageDown` | next editor |  |
| `Option-Cmd-Up` | `Alt-Shift-Up` | add a cursor above |  |
| `Option-Cmd-W` | `Alt-W` | find: toggle whole word |  |
| `Option-Cmd-Z` | `Alt-Z` | toggle word wrap |  |
