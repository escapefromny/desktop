# Web browsers

Gecko, Chromium-family and other browsers, then the rules all browsers share. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Firefox family

Section: `browsers.firefox` · Slot: `keymaps/40-browsers.toml` · position 1

Context: `{ app = "@browsers_firefox", context = "gui", feature = "browser_shortcuts" }`

Test: `{ app = "firefox" }`

The suspend timeout for this group is 1 s (see roles-and-modmaps.md). Users should also set `ui.key.menuAccessKeyFocuses=false`; `cabbie doctor` reports it.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-1` | `Alt-1` | go to tab 1 | Firefox uses Alt+digit |
| `Cmd-2` | `Alt-2` | go to tab 2 | Firefox uses Alt+digit |
| `Cmd-3` | `Alt-3` | go to tab 3 | Firefox uses Alt+digit |
| `Cmd-4` | `Alt-4` | go to tab 4 | Firefox uses Alt+digit |
| `Cmd-5` | `Alt-5` | go to tab 5 | Firefox uses Alt+digit |
| `Cmd-6` | `Alt-6` | go to tab 6 | Firefox uses Alt+digit |
| `Cmd-7` | `Alt-7` | go to tab 7 | Firefox uses Alt+digit |
| `Cmd-8` | `Alt-8` | go to tab 8 | Firefox uses Alt+digit |
| `Cmd-9` | `Alt-9` | go to the last tab | Firefox uses Alt+digit |
| `Cmd-Backspace` | `[Shift-Home, Backspace]` | delete to the start of the line | Gecko ignores Ctrl-Shift-Backspace |
| `Cmd-Comma` | `[Ctrl-T, sleep(200), text("about:preferences"), sleep(200), Enter]` | open Settings in a new tab | Firefox has no settings shortcut; also fires for a role-less Ctrl (see README); Also matches a Ctrl with no role (gaps.md G3). |
| `Cmd-Delete` | `[Shift-End, Delete]` | delete to the end of the line |  |
| `Shift-Cmd-Equal` | `ignore` | do nothing | as above |
| `Shift-Cmd-Minus` | `ignore` | do nothing | keeps alternate zoom from being mistaken for tab navigation |
| `Shift-Cmd-N` | `Ctrl-Shift-P` | open a private window | matches other browsers |

### Zotero

Section: `browsers.zotero` · Slot: `keymaps/40-browsers.toml` · position 2

Context: `{ app = ".*zotero.*", context = "gui", feature = "macos_globals" }`

Test: `{ app = "Zotero" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Shift-Option-Cmd-I` | `Ctrl-Alt-Shift-I` | import from the clipboard | Zotero owns this chord; it shadows the diagnostics multitap here |

### Vivaldi settings window

Section: `browsers.vivaldi-settings` · Slot: `keymaps/40-browsers.toml` · position 3

Context: `{ app = "vivaldi.*", context = "gui", feature = "browser_shortcuts", title = "vivaldi settings:.*vivaldi" }`

Test: `{ app = "vivaldi-stable", title = "Vivaldi Settings: General - Vivaldi" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Esc` | `Alt-F4` | close the settings window |  |

### Vivaldi

Section: `browsers.vivaldi` · Slot: `keymaps/40-browsers.toml` · position 4

Context: `{ app = "vivaldi.*", context = "gui", feature = "browser_shortcuts" }`

Test: `{ app = "vivaldi-stable" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Comma` | `[F10, sleep(200), S]` | open settings through the menu | menu macro, as above; also fires for a role-less Ctrl; Also matches a Ctrl with no role (gaps.md G3). |
| `Cmd-Slash` | `[F10, sleep(200), H, sleep(200), K]` | show the keyboard cheat sheet through the menu | menu macro; the direct chords collide with KDE Plasma globals |

### Falkon

Section: `browsers.falkon` · Slot: `keymaps/40-browsers.toml` · position 5

Context: `{ app = "org.kde.falkon|falkon", context = "gui", feature = "browser_shortcuts" }`

Test: `{ app = "org.kde.falkon" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Comma` | `Ctrl-Shift-Comma` | open preferences |  |

### Brave

Section: `browsers.brave` · Slot: `keymaps/40-browsers.toml` · position 6

Context: `{ app = "brave-browser", context = "gui", feature = "browser_shortcuts" }`

Test: `{ app = "brave-browser" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Q` | `Ctrl-Q` | quit Brave | shadow: same as the role default; stops the Chrome rule (Alt-F4). Needs Brave set to quit on Ctrl-Q |

### Chromium family

Section: `browsers.chrome` · Slot: `keymaps/40-browsers.toml` · position 7

Context: `{ app = "@browsers_chrome", context = "gui", feature = "browser_shortcuts" }`

Test: `{ app = "google-chrome" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Comma` | `[Ctrl-T, sleep(200), text("chrome://settings"), sleep(200), Enter]` | open settings in a new tab | also fires for a role-less Ctrl; Also matches a Ctrl with no role (gaps.md G3). |
| `Shift-Cmd-J` | `Ctrl-J` | open downloads |  |
| `Cmd-LeftBrace` | `Alt-Left` | back in history |  |
| `Cmd-Q` | `Alt-F4` | quit the browser window |  |
| `Cmd-RightBrace` | `Alt-Right` | forward in history |  |
| `Option-Cmd-U` | `Ctrl-U` | view page source |  |
| `Cmd-Y` | `Ctrl-H` | open history |  |

### Every browser

Section: `browsers.all` · Slot: `keymaps/40-browsers.toml` · position 8

Context: `{ app = "@browsers", context = "gui", feature = "browser_shortcuts" }`

Test: `{ app = "discord" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Option-Cmd-I` | `Ctrl-Shift-I` | open developer tools |  |
| `Option-Cmd-J` | `Ctrl-Shift-J` | open the developer console |  |
| `Option-Cmd-Left` | `Ctrl-PageUp` | previous tab |  |
| `Ctrl-PageDown` | `Ctrl-PageDown` | next tab | as above |
| `Ctrl-PageUp` | `Ctrl-PageUp` | previous tab | physical Ctrl would otherwise arrive as Super |
| `Cmd-Q` | `Ctrl-Q` | quit the browser |  |
| `Option-Cmd-Right` | `Ctrl-PageDown` | next tab |  |
