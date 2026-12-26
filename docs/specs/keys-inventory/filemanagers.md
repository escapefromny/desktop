# File managers, shared rules

Open/Save dialogs and the Finder-style keys every file manager gets. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Open and Save dialogs (GNOME portal and Gecko browsers)

Section: `fm.xdg-dialogs` · Slot: `keymaps/35-filemanagers.toml` · position 19

Context: `{ app = "@file_open_save_dialogs", context = "gui", feature = "dialog_ergo" }`

Test: `{ app = "xdg-desktop-portal-gnome", title = "Save As" }`

Matched by class and exact title (`Open File`, `Save As`).

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Down` | `Enter` | open the selected folder or file |  |
| `Cmd-Left` | `Alt-Left` | go back |  |
| `Cmd-Right` | `Alt-Right` | go forward |  |
| `Cmd-Up` | `Alt-Up` | go to the parent folder |  |

### Every file manager (Finder-style keys and Enter-to-rename)

Section: `fm.general` · Slot: `keymaps/35-filemanagers.toml` · position 20

Context: `{ app = "@filemanagers", context = "gui", feature = "finder_mods" }`

Test: `[{ app = "caja" }, { app = "nemo" }]`

Last of the file-manager sections; each per-app section above wins for the keys it lists. The latch rows implement Enter-to-rename (see enter-to-rename.md for the state rules).

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Backspace` | `Delete` | move to trash | Shadowed under test 2 by `fm.nemo`. |
| `Cmd-Comma` | `[Alt-E, N]` | open preferences through the Edit menu |  |
| `Cmd-Delete` | `ignore` | do nothing | blocks Ctrl-Delete from reaching the app |
| `Shift-Cmd-Dot` | `Ctrl-H` | show or hide hidden files |  |
| `Cmd-Down` | `[Enter, set(enter_rename=true)]` | open the selection and re-arm Enter-to-rename |  |
| `Enter` | `latch(enter_rename, on=F2, off=Enter, then=toggle)` | rename the selection (F2); the next Enter confirms | Enter-to-rename |
| `Shift-Cmd-Enter` | `Enter` | a plain Enter, whatever the rename state | escape hatch |
| `Esc` | `[Esc, set(enter_rename=true)]` | cancel and re-arm Enter-to-rename |  |
| `Cmd-F` | `[Ctrl-F, set(enter_rename=false)]` | search; Enter becomes plain Enter |  |
| `Cmd-I` | `Alt-Enter` | open properties (Get Info) |  |
| `Cmd-L` | `[Ctrl-L, set(enter_rename=false)]` | focus the location bar; Enter becomes plain Enter |  |
| `Cmd-Left` | `latch(enter_rename, on=Alt-Left, off=Home, then=keep)` | go back; while renaming, move to line start | rename state off means a name field has focus |
| `Shift-Cmd-Left` | `bind(Ctrl-PageUp)` | previous tab |  |
| `Cmd-LeftBrace` | `Alt-Left` | go back |  |
| `Shift-Cmd-LeftBrace` | `bind(Ctrl-PageUp)` | previous tab (held Cmd keeps stepping) |  |
| `Shift-Cmd-N` | `[Ctrl-Shift-N, set(enter_rename=false)]` | new folder; Enter becomes plain Enter for naming it |  |
| `Ctrl-Cmd-O` | `Ctrl-Shift-O` | open in a new window or tab | what happens depends on the app; Shadowed under test 1 by `fm.caja`. |
| `Cmd-Right` | `latch(enter_rename, on=Alt-Right, off=End, then=keep)` | go forward; while renaming, move to line end | as above |
| `Shift-Cmd-Right` | `bind(Ctrl-PageDown)` | next tab |  |
| `Cmd-RightBrace` | `Alt-Right` | go forward |  |
| `Shift-Cmd-RightBrace` | `bind(Ctrl-PageDown)` | next tab (held Cmd keeps stepping) |  |
| `Shift-Cmd-Space` | `[Ctrl-Shift-Space, set(enter_rename=false)]` | pass the alternate overview chord; Enter becomes plain Enter |  |
| `Cmd-Up` | `[Alt-Up, set(enter_rename=true)]` | go to the parent folder and re-arm Enter-to-rename |  |
