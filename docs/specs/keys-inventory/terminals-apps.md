# Terminals, per app

Each terminal's own fixes, ahead of the desktop terminal rules and the shared terminal table. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Konsole: switching tabs

Section: `terminals.konsole-tabs` · Slot: `keymaps/60-terminals.toml` · position 1

Context: `{ context = "terminal", feature = "terminal_ergo", app = "konsole|org.kde.konsole" }`

Test: `{ app = "org.kde.konsole" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Grave` | `bind(Shift-Left)` | previous tab |  |
| `Shift-Cmd-LeftBrace` | `bind(Shift-Left)` | previous tab |  |
| `Shift-Cmd-RightBrace` | `bind(Shift-Right)` | next tab |  |
| `Ctrl-Tab` | `bind(Shift-Right)` | next tab | Konsole switches tabs with Shift-Right |
| `Ctrl-Shift-Tab` | `bind(Shift-Left)` | previous tab |  |

### elementary Terminal and kitty: tab switching

Section: `terminals.elementary-kitty-tabs` · Slot: `keymaps/60-terminals.toml` · position 2

Context: `{ context = "terminal", feature = "terminal_ergo", app = "io.elementary.terminal|kitty" }`

Test: `{ app = "io.elementary.terminal" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Grave` | `bind(Ctrl-Shift-Left)` | previous tab |  |
| `Ctrl-Tab` | `bind(Ctrl-Shift-Right)` | next tab |  |
| `Ctrl-Shift-Tab` | `bind(Ctrl-Shift-Left)` | previous tab |  |

### Alacritty

Section: `terminals.alacritty` · Slot: `keymaps/60-terminals.toml` · position 4

Context: `{ context = "terminal", feature = "terminal_ergo", app = "alacritty" }`

Test: `{ app = "Alacritty" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-K` | `Ctrl-L` | clear the screen |  |

### Contour

Section: `terminals.contour` · Slot: `keymaps/60-terminals.toml` · position 5

Context: `{ context = "terminal", feature = "terminal_ergo", app = "contour" }`

Test: `{ app = "contour" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Minus` | `Ctrl-Shift-Minus` | make the font smaller | Contour wants Ctrl-Shift-Minus |

### COSMIC Terminal

Section: `terminals.cosmic-term` · Slot: `keymaps/60-terminals.toml` · position 6

Context: `{ context = "terminal", feature = "terminal_ergo", app = "com.system76.cosmicterm" }`

Test: `{ app = "com.system76.CosmicTerm" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Equal` | `Ctrl-Equal` | make the font larger | COSMIC Terminal wants Ctrl-Equal, not Ctrl-Shift-Equal |

### Deepin Terminal

Section: `terminals.deepin-term` · Slot: `keymaps/60-terminals.toml` · position 7

Context: `{ context = "terminal", feature = "terminal_ergo", app = "deepin-terminal" }`

Test: `{ app = "deepin-terminal" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Equal` | `Ctrl-Equal` | make the font larger |  |
| `Cmd-J` | `ignore` | do nothing | keeps Cmd-J from splitting the window |
| `Cmd-Minus` | `Ctrl-Minus` | make the font smaller |  |
| `Cmd-W` | `Alt-W` | close the current tab only | Ctrl-Shift-W closes the other tabs here |

### EscapeFromNY Terminal

Section: `terminals.escapefromny` · Slot: `keymaps/60-terminals.toml` · position 8

Context: `{ context = "terminal", feature = "terminal_ergo", app = "org.escapefromny.terminal" }`

Test: `{ app = "org.escapefromny.Terminal" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-A` | `Ctrl-Shift-A` | select what is typed |  |
| `Shift-Cmd-C` | `Ctrl-Alt-C` | copy the block's command |  |
| `Shift-Option-Cmd-C` | `Ctrl-Alt-O` | copy the block's output |  |
| `Shift-Cmd-D` | `Ctrl-Shift-E` | split down |  |
| `Shift-Option-F` | `Ctrl-Alt-F` | filter the block |  |
| `Cmd-K` | `Ctrl-Shift-K` | clear finished blocks |  |
| `Shift-Cmd-W` | `Ctrl-Alt-W` | close the window |  |
| `Cmd-X` | `Ctrl-Shift-X` | cut |  |
| `Cmd-Up` | `Ctrl-Shift-Up` | select the older block |  |
| `Cmd-Down` | `Ctrl-Shift-Down` | select the newer block |  |
| `Option-Cmd-Left` | `Alt-Shift-Left` | go to the pane on the left |  |
| `Option-Cmd-Right` | `Alt-Shift-Right` | go to the pane on the right |  |
| `Option-Cmd-Up` | `Alt-Shift-Up` | go to the pane above |  |
| `Option-Cmd-Down` | `Alt-Shift-Down` | go to the pane below |  |
| `Cmd-1` | `Alt-1` | go to tab 1 |  |
| `Cmd-2` | `Alt-2` | go to tab 2 |  |
| `Cmd-3` | `Alt-3` | go to tab 3 |  |
| `Cmd-4` | `Alt-4` | go to tab 4 |  |
| `Cmd-5` | `Alt-5` | go to tab 5 |  |
| `Cmd-6` | `Alt-6` | go to tab 6 |  |
| `Cmd-7` | `Alt-7` | go to tab 7 |  |
| `Cmd-8` | `Alt-8` | go to tab 8 |  |
| `Cmd-9` | `Alt-9` | go to the last tab |  |

### Ghostty

Section: `terminals.ghostty` · Slot: `keymaps/60-terminals.toml` · position 9

Context: `{ context = "terminal", feature = "terminal_ergo", app = ".*ghostty.*" }`

Test: `{ app = "com.mitchellh.ghostty" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-D` | `Ctrl-Shift-O` | split right |  |
| `Shift-Cmd-D` | `Ctrl-Shift-E` | split down |  |
| `Cmd-Equal` | `Ctrl-Equal` | make the font larger |  |
| `Option-Cmd-I` | `Ctrl-Shift-I` | open the inspector |  |
| `Cmd-K` | `Ctrl-L` | clear the screen |  |

### Hyper

Section: `terminals.hyper` · Slot: `keymaps/60-terminals.toml` · position 10

Context: `{ context = "terminal", feature = "terminal_ergo", app = "hyper" }`

Test: `{ app = "Hyper" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Equal` | `Ctrl-Equal` | make the font larger |  |
| `Ctrl-Tab` | `bind(Ctrl-Tab)` | next tab |  |
| `Ctrl-Shift-Tab` | `bind(Ctrl-Shift-Tab)` | previous tab |  |

### kitty

Section: `terminals.kitty` · Slot: `keymaps/60-terminals.toml` · position 11

Context: `{ context = "terminal", feature = "terminal_ergo", app = "kitty" }`

Test: `{ app = "kitty" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-K` | `Ctrl-L` | clear the screen | macOS kitty chord |
| `Cmd-L` | `Ctrl-L` | clear the screen |  |

### Konsole

Section: `terminals.konsole` · Slot: `keymaps/60-terminals.toml` · position 12

Context: `{ context = "terminal", feature = "terminal_ergo", app = "konsole|org.kde.konsole" }`

Test: `{ app = "konsole" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-0` | `Ctrl-Alt-0` | reset the font size |  |
| `Cmd-Comma` | `Ctrl-Shift-Comma` | open settings |  |
| `Cmd-K` | `Ctrl-Shift-K` | clear scrollback and reset |  |

### Terminology

Section: `terminals.terminology` · Slot: `keymaps/60-terminals.toml` · position 13

Context: `{ context = "terminal", feature = "terminal_ergo", app = "terminology" }`

Test: `{ app = "terminology" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-0` | `Ctrl-Alt-0` | reset the font size |  |
| `Cmd-C` | `Alt-W` | copy the selection to the clipboard buffer |  |
| `Cmd-Equal` | `Ctrl-Alt-Equal` | make the font larger |  |
| `Cmd-Minus` | `Ctrl-Alt-Minus` | make the font smaller |  |
| `Cmd-V` | `Alt-Enter` | paste the clipboard buffer |  |
| `Cmd-W` | `Ctrl-Shift-End` | close the focused tab |  |

### Wave

Section: `terminals.wave` · Slot: `keymaps/60-terminals.toml` · position 14

Context: `{ context = "terminal", feature = "terminal_ergo", app = "wave" }`

Test: `{ app = "Wave" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-N` | `Alt-N` | new terminal block |  |
| `Shift-Cmd-N` | `Alt-Shift-N` | new window |  |
| `Cmd-T` | `Alt-T` | new tab |  |
| `Cmd-W` | `Alt-W` | close the current block |  |
| `Shift-Cmd-W` | `Alt-Shift-W` | close the current tab |  |

### Xfce Terminal

Section: `terminals.xfce4-terminal` · Slot: `keymaps/60-terminals.toml` · position 15

Context: `{ context = "terminal", feature = "terminal_ergo", app = "xfce4-terminal" }`

Test: `{ app = "xfce4-terminal" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Comma` | `[Alt-E, sleep(100), E]` | open preferences through the Edit menu | the pause lets the menu open |
