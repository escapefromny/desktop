# Dialogs and tab fixes

Cmd-W closing preference-style windows, and apps whose tab keys differ from the browser convention. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Dialogs that Cmd-W closes with Escape

Section: `dialogs.escape` · Slot: `keymaps/50-dialogs.toml` · position 1

Context: `{ app = "@dialogs_escape", context = ["gui", "terminal"], feature = "dialog_ergo" }`

Test: `{ app = "org.gnome.Nautilus", title = "Preferences" }`

The group rules pair a class with a title (see groups.md). Some match terminal-class windows, so the section is active in both contexts.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-W` | `[Esc, set(enter_rename=true)]` | close the dialog with Escape and re-arm Enter-to-rename | these dialogs ignore Ctrl-W |

### Dialogs that Cmd-W closes as a window, Manjaro GNOME

Section: `dialogs.closewin-manjaro` · Slot: `keymaps/50-dialogs.toml` · position 2

Context: `{ app = "@dialogs_closewin", context = ["gui", "terminal"], feature = "dialog_ergo", distro = "manjaro", desktop = "gnome" }`

Test: `{ app = "gnome-control-center", title = "Displays", distro = "manjaro", desktop = "gnome" }`

Wins over the next section on Manjaro GNOME, where the close-window chord is Super-Q.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-W` | `[Super-Q, set(enter_rename=true)]` | close the window and re-arm Enter-to-rename |  |

### Dialogs that Cmd-W closes as a window

Section: `dialogs.closewin` · Slot: `keymaps/50-dialogs.toml` · position 3

Context: `{ app = "@dialogs_closewin", context = ["gui", "terminal"], feature = "dialog_ergo" }`

Test: `{ app = "gnome-control-center", title = "Displays" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-W` | `[Alt-F4, set(enter_rename=true)]` | close the window and re-arm Enter-to-rename | these windows have no tab to close |

### Apps whose tabs move with Ctrl-Tab

Section: `dialogs.tabs-ctrl-tab` · Slot: `keymaps/50-dialogs.toml` · position 4

Context: `{ app = "@tab_ctrl_tab", context = ["gui", "terminal"], feature = "dialog_ergo" }`

Test: `[{ app = "kitty" }, { app = "console" }]`

Most apps in this group are terminals, but its `.*console` rule also matches GUI apps whose class ends in "console" (test 2), so the section is active in both contexts.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Shift-Cmd-Left` | `bind(Ctrl-Shift-Tab)` | previous tab |  |
| `Shift-Cmd-LeftBrace` | `bind(Ctrl-Shift-Tab)` | previous tab |  |
| `Shift-Cmd-Right` | `bind(Ctrl-Tab)` | next tab |  |
| `Shift-Cmd-RightBrace` | `bind(Ctrl-Tab)` | next tab |  |

### Apps whose tabs move with Ctrl-Alt-PageUp/PageDown

Section: `dialogs.tabs-ctrl-alt-pgup` · Slot: `keymaps/50-dialogs.toml` · position 5

Context: `{ app = "@tab_ctrl_alt_pgup", context = "gui", feature = "dialog_ergo" }`

Test: `{ app = "gedit" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Shift-Cmd-LeftBrace` | `bind(Ctrl-Alt-PageUp)` | previous tab |  |
| `Shift-Cmd-RightBrace` | `bind(Ctrl-Alt-PageDown)` | next tab |  |
