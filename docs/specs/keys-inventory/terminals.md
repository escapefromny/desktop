# Terminals, shared rules

The copy fix for two terminals, then the table every terminal gets. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Ptyxis and Konsole: copy without killing the process

Section: `terminals.sigint-preventer` · Slot: `keymaps/60-terminals.toml` · position 3

Context: `{ context = "terminal", feature = "terminal_ergo", app = "@sigint_preventer" }`

Test: `{ app = "org.gnome.Ptyxis" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-C` | `Ctrl-Insert` | copy | with no selection these terminals turn Ctrl-Shift-C into SIGINT; Ctrl-Insert at worst prints a short escape sequence. Binding Copy to Ctrl-Insert in the terminal removes even that |

### Every terminal

Section: `terminals.general` · Slot: `keymaps/60-terminals.toml` · position 26

Context: `{ context = "terminal", feature = "terminal_ergo", app = "@terminals" }`

Test: `{ app = "gnome-terminal" }`

Terminals take Ctrl-Shift for their own commands, so most Cmd chords gain Shift. Physical Ctrl stays a real Ctrl in terminals, so ^C, ^R and friends need no entry. Cmd-A is deliberately not mapped: it would break select-all in the GNOME overview search field whenever a terminal had focus before.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Option-Backspace` | `Ctrl-W` | delete the word left of the cursor |  |
| `Cmd-Backspace` | `Ctrl-U` | delete to the start of the line | readline line-kill |
| `Cmd-C` | `Ctrl-Shift-C` | copy |  |
| `Cmd-D` | `Ctrl-Shift-D` | split (where the terminal supports it) |  |
| `Option-Delete` | `[Esc, D]` | delete the word right of the cursor | Esc then d is readline's kill-word |
| `Cmd-Delete` | `Ctrl-K` | delete to the end of the line | readline kill-line |
| `Cmd-Dot` | `Ctrl-C` | interrupt (Ctrl-C) | macOS Cmd-. cancels a command |
| `Cmd-Equal` | `Ctrl-Shift-Equal` | make the font larger |  |
| `Cmd-F` | `Ctrl-Shift-F` | find |  |
| `Ctrl-Cmd-F` | `Alt-F10` | toggle maximized |  |
| `Ctrl-Cmd-F1` | `Ctrl-Alt-F1` | switch to virtual console 1 | keeps the TTYs on their usual keys |
| `Ctrl-Cmd-F2` | `Ctrl-Alt-F2` | switch to virtual console 2 | keeps the TTYs on their usual keys |
| `Ctrl-Cmd-F3` | `Ctrl-Alt-F3` | switch to virtual console 3 | keeps the TTYs on their usual keys |
| `Ctrl-Cmd-F4` | `Ctrl-Alt-F4` | switch to virtual console 4 | keeps the TTYs on their usual keys |
| `Ctrl-Cmd-F5` | `Ctrl-Alt-F5` | switch to virtual console 5 | keeps the TTYs on their usual keys |
| `Ctrl-Cmd-F6` | `Ctrl-Alt-F6` | switch to virtual console 6 | keeps the TTYs on their usual keys |
| `Ctrl-Cmd-F7` | `Ctrl-Alt-F7` | switch to virtual console 7 | keeps the TTYs on their usual keys |
| `Ctrl-Grave` | `Ctrl-PageUp` | previous tab |  |
| `Cmd-L` | `Ctrl-Shift-L` | clear (where the terminal supports it) |  |
| `Shift-Cmd-Left` | `bind(Ctrl-PageUp)` | previous tab |  |
| `Cmd-LeftBrace` | `Ctrl-Shift-LeftBrace` | the terminal's Ctrl-Shift-[ action |  |
| `Cmd-Minus` | `Ctrl-Minus` | make the font smaller |  |
| `Cmd-N` | `Ctrl-Shift-N` | new window |  |
| `Shift-Cmd-Right` | `bind(Ctrl-PageDown)` | next tab |  |
| `Cmd-RightBrace` | `Ctrl-Shift-RightBrace` | the terminal's Ctrl-Shift-] action |  |
| `Cmd-S` | `Ctrl-Shift-S` | save (where the terminal supports it) |  |
| `Cmd-T` | `Ctrl-Shift-T` | new tab |  |
| `Ctrl-Tab` | `Ctrl-PageDown` | next tab |  |
| `Ctrl-Shift-Tab` | `Ctrl-PageUp` | previous tab |  |
| `Cmd-V` | `Ctrl-Shift-V` | paste |  |
| `Cmd-W` | `Ctrl-Shift-W` | close the tab or window |  |
