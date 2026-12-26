# Individual apps

Mail, network, torrent, download, media, image and office apps. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Thunderbird and Betterbird: message compose window

Section: `apps.thunderbird-compose` · Slot: `keymaps/30-apps.toml` · position 1

Context: `{ app = "@thunderbirds", title = "@thunderbird_compose_titles", context = "gui", feature = "macos_globals" }`

Test: `{ app = "thunderbird", title = "Write: (no subject)" }`

Only compose windows get the line-delete pair. The compose title match is what keeps Cmd-Delete out of the message list (see the non-compose section and lessons.md).

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Backspace` | `[Shift-Home, Backspace]` | delete from the cursor to the start of the line | Gecko ignores Ctrl-Shift-Backspace, so select to line start and delete |
| `Cmd-Delete` | `[Shift-End, Delete]` | delete from the cursor to the end of the line | safe only here: in the message list Shift-End selects to the end of the folder and Delete deletes it |
| `Option-Cmd-I` | `Ctrl-Shift-I` | open developer tools |  |

### Thunderbird and Betterbird: every window except compose

Section: `apps.thunderbird-main` · Slot: `keymaps/30-apps.toml` · position 2

Context: `{ app = "@thunderbirds", not_title = "@thunderbird_compose_titles", context = "gui", feature = "macos_globals" }`

Test: `{ app = "thunderbird", title = "Inbox - Mozilla Thunderbird" }`

Cmd-Delete is deliberately absent here; it must stay unmapped in these windows.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Option-Cmd-I` | `Ctrl-Shift-I` | open developer tools |  |
| `Option-Cmd-Left` | `bind(Ctrl-PageUp)` | previous tab (held Cmd keeps stepping) | the macOS Thunderbird tab shortcut |
| `Option-Cmd-Right` | `bind(Ctrl-PageDown)` | next tab (held Cmd keeps stepping) | the macOS Thunderbird tab shortcut |

### Angry IP Scanner

Section: `apps.angry-ip-scanner` · Slot: `keymaps/30-apps.toml` · position 3

Context: `{ app = "angry.*ip.*scanner", context = "gui", feature = "macos_globals" }`

Test: `{ app = "Angry IP Scanner" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Comma` | `Ctrl-Shift-P` | open preferences |  |
| `Shift-Cmd-Comma` | `Ctrl-Shift-O` | open the fetcher selection |  |
| `Cmd-I` | `Ctrl-I` | invert the selection |  |
| `Cmd-N` | `Ctrl-H` | jump to the next live host |  |
| `Shift-Cmd-N` | `Ctrl-Shift-H` | jump to the previous live host |  |

### Transmission

Section: `apps.transmission` · Slot: `keymaps/30-apps.toml` · position 4

Context: `{ app = "@transmissions", context = "gui", feature = "macos_globals" }`

Test: `{ app = "transmission-gtk" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Comma` | `[Alt-E, P]` | open preferences through the Edit menu | no direct preferences shortcut |
| `Cmd-I` | `Alt-Enter` | open the torrent properties |  |

### JDownloader

Section: `apps.jdownloader` · Slot: `keymaps/30-apps.toml` · position 5

Context: `{ app = "@jdownloader", context = "gui", feature = "macos_globals" }`

Test: `{ app = "jdownloader" }`

The group also matches class `java-lang-Thread` with a `JDownloader…` title, which is what the app reports after an auto-update. Tab navigation lives here rather than in the shared tab fix because of that title rule.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Backspace` | `Delete` | remove the download from the list |  |
| `Cmd-Comma` | `Ctrl-P` | open settings |  |
| `Cmd-I` | `Alt-Enter` | open properties |  |
| `Shift-Cmd-Left` | `bind(Ctrl-Shift-Tab)` | previous tab |  |
| `Shift-Cmd-LeftBrace` | `bind(Ctrl-Shift-Tab)` | previous tab |  |
| `Shift-Cmd-Right` | `bind(Ctrl-Tab)` | next tab |  |
| `Shift-Cmd-RightBrace` | `bind(Ctrl-Tab)` | next tab |  |

### Totem (GNOME Videos)

Section: `apps.totem` · Slot: `keymaps/30-apps.toml` · position 6

Context: `{ app = "totem", context = "gui", feature = "macos_globals" }`

Test: `{ app = "totem" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Dot` | `Ctrl-Q` | stop playback by quitting | the player has no Stop command |

### Eye of GNOME (eog)

Section: `apps.eog` · Slot: `keymaps/30-apps.toml` · position 7

Context: `{ app = "eog", context = "gui", feature = "macos_globals" }`

Test: `{ app = "eog" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-I` | `Alt-Enter` | show image properties |  |

### LibreOffice Writer

Section: `apps.libreoffice-writer` · Slot: `keymaps/30-apps.toml` · position 8

Context: `{ app = "libreoffice-writer", context = "gui", feature = "macos_globals" }`

Test: `{ app = "libreoffice-writer" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Comma` | `Alt-F12` | open Tools > Options |  |
