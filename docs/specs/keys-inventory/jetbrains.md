# JetBrains IDEs

Every `jetbrains-*` window except the Toolbox app. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### JetBrains IDEs (not the Toolbox app)

Section: `editors.jetbrains` · Slot: `keymaps/45-editors.toml` · position 1

Context: `{ app = "@jetbrains", context = "gui", feature = "macos_globals" }`

Test: `{ app = "jetbrains-idea" }`

The macOS default keymap, mapped onto the IDE's Linux default keymap.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-0` | `Ctrl-0` | go to numbered bookmark 0 |  |
| `Cmd-0` | `Alt-0` | open the matching tool window |  |
| `Ctrl-1` | `Ctrl-1` | go to numbered bookmark 1 |  |
| `Cmd-1` | `Alt-1` | open the matching tool window |  |
| `Ctrl-2` | `Ctrl-2` | go to numbered bookmark 2 |  |
| `Cmd-2` | `Alt-2` | open the matching tool window |  |
| `Ctrl-3` | `Ctrl-3` | go to numbered bookmark 3 |  |
| `Cmd-3` | `Alt-3` | open the matching tool window |  |
| `Ctrl-4` | `Ctrl-4` | go to numbered bookmark 4 |  |
| `Cmd-4` | `Alt-4` | open the matching tool window |  |
| `Ctrl-5` | `Ctrl-5` | go to numbered bookmark 5 |  |
| `Cmd-5` | `Alt-5` | open the matching tool window |  |
| `Ctrl-6` | `Ctrl-6` | go to numbered bookmark 6 |  |
| `Cmd-6` | `Alt-6` | open the matching tool window |  |
| `Ctrl-7` | `Ctrl-7` | go to numbered bookmark 7 |  |
| `Cmd-7` | `Alt-7` | open the matching tool window |  |
| `Ctrl-8` | `Ctrl-8` | go to numbered bookmark 8 |  |
| `Cmd-8` | `Alt-8` | open the matching tool window |  |
| `Ctrl-9` | `Ctrl-9` | go to numbered bookmark 9 |  |
| `Cmd-9` | `Alt-9` | open the matching tool window |  |
| `Option-Backspace` | `Ctrl-Backspace` | delete to the start of the word |  |
| `Cmd-Backspace` | `Ctrl-Y` | delete the line at the caret |  |
| `Ctrl-C` | `Ctrl-C` | send a real Ctrl-C (interrupt) | physical Ctrl is Super in GUI apps; the IDE terminal needs Ctrl-C |
| `Cmd-Comma` | `Ctrl-Alt-S` | open Settings |  |
| `Ctrl-D` | `Shift-F9` | debug |  |
| `Ctrl-Shift-D` | `Ctrl-Shift-F9` | debug the context configuration |  |
| `Ctrl-Option-D` | `Alt-Shift-F9` | choose a configuration and debug |  |
| `Option-Delete` | `Ctrl-Delete` | delete to the end of the word |  |
| `Cmd-Delete` | `Alt-Delete` | safe delete |  |
| `Option-Down` | `Ctrl-Shift-W` | shrink the selection |  |
| `Cmd-Down` | `Ctrl-Enter` | jump to source |  |
| `Ctrl-Shift-Down` | `Alt-Down` | next method |  |
| `Cmd-Equal` | `Ctrl-KpPlus` | expand the code block |  |
| `Shift-Cmd-Equal` | `Ctrl-Shift-KpPlus` | expand all |  |
| `F1` | `Ctrl-Q` | quick documentation | the current macOS default |
| `F3` | `F11` | toggle bookmark |  |
| `Option-F3` | `Ctrl-F11` | toggle bookmark with mnemonic |  |
| `Cmd-F3` | `Shift-F11` | show bookmarks |  |
| `Ctrl-G` | `Alt-J` | select the next occurrence |  |
| `Cmd-G` | `F3` | find next |  |
| `Ctrl-Shift-G` | `Alt-Shift-J` | unselect the last occurrence |  |
| `Ctrl-Cmd-G` | `Ctrl-Alt-Shift-J` | select all occurrences |  |
| `Shift-Cmd-G` | `Shift-F3` | find previous |  |
| `Ctrl-Grave` | `Ctrl-Grave` | quick-switch the current scheme |  |
| `Ctrl-H` | `Ctrl-H` | type hierarchy |  |
| `Ctrl-Option-H` | `Ctrl-Alt-H` | call hierarchy |  |
| `Option-Home` | `Alt-Home` | show the navigation bar | shadow: same as the role default; keeps later rules off it |
| `Ctrl-I` | `Ctrl-I` | implement methods |  |
| `Ctrl-Option-I` | `Ctrl-Alt-I` | auto-indent lines |  |
| `Ctrl-J` | `Ctrl-Q` | quick documentation (legacy chord) |  |
| `Ctrl-Shift-J` | `Ctrl-Shift-J` | smart line join |  |
| `Cmd-L` | `Ctrl-G` | go to line |  |
| `Ctrl-Left` | `Alt-Left` | previous editor tab |  |
| `Cmd-LeftBrace` | `Alt-Shift-Left` | navigate back |  |
| `Cmd-Minus` | `Ctrl-KpMinus` | collapse the code block |  |
| `Shift-Cmd-Minus` | `Ctrl-Shift-KpMinus` | collapse all |  |
| `Cmd-N` | `Alt-Insert` | generate code |  |
| `Ctrl-O` | `Ctrl-O` | override methods |  |
| `Cmd-O` | `Ctrl-N` | go to class |  |
| `Ctrl-Option-O` | `Ctrl-Alt-O` | optimize imports |  |
| `Shift-Cmd-O` | `Ctrl-Shift-N` | go to file |  |
| `Option-Cmd-O` | `Ctrl-Alt-Shift-N` | go to symbol |  |
| `Ctrl-Shift-Q` | `Alt-Q` | show context info | possibly a legacy macOS chord |
| `Ctrl-R` | `Shift-F10` | run |  |
| `Ctrl-Shift-R` | `Ctrl-Shift-F10` | run the context configuration |  |
| `Ctrl-Option-R` | `Alt-Shift-F10` | choose a configuration and run |  |
| `Option-Cmd-R` | `F9` | resume the program (debugger) |  |
| `Ctrl-Right` | `Alt-Right` | next editor tab |  |
| `Cmd-RightBrace` | `Alt-Shift-Right` | navigate forward |  |
| `Cmd-Semicolon` | `Ctrl-Alt-Shift-S` | open Project Structure |  |
| `Option-Space` | `Ctrl-Shift-I` | quick definition |  |
| `Ctrl-T` | `Ctrl-Alt-Shift-T` | Refactor This |  |
| `Option-Up` | `Ctrl-W` | extend the selection |  |
| `Ctrl-Shift-Up` | `Alt-Up` | previous method |  |
| `Ctrl-V` | `Alt-Grave` | VCS quick popup |  |
| `Cmd-W` | `Ctrl-F4` | close the editor tab |  |
| `Cmd-Y` | `Ctrl-Shift-I` | quick definition |  |
