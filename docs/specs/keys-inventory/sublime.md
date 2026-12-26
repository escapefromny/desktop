# Sublime Text

Keyboard-type fixes, then the main table. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Sublime Text, Chromebook and IBM keyboards

Section: `editors.sublime-cbk` · Slot: `keymaps/45-editors.toml` · position 8

Context: `{ app = "@sublimes", context = "gui", feature = "macos_globals", kbtype = ["chromebook", "ibm"] }`

Test: `{ app = "sublime_text", kbtype = "ibm", features_off = ["level3_left_alt"] }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Option-C` | `Ctrl-C` | send a real Ctrl-C | With every feature on (the default), `level3.left-option` takes this combo first. |
| `Option-Cmd-G` | `Alt-Refresh` | find all under the cursor | also fires for a role-less Ctrl; Also matches a Ctrl with no role (gaps.md G3). |
| `Option-Refresh` | `ignore` | do nothing | frees the Linux find_all_under chord |
| `Option-X` | `Ctrl-X` | send a real Ctrl-X | With every feature on (the default), `level3.left-option` takes this combo first. |

### Sublime Text, Apple and Windows keyboards

Section: `editors.sublime-mac` · Slot: `keymaps/45-editors.toml` · position 9

Context: `{ app = "@sublimes", context = "gui", feature = "macos_globals", kbtype = ["apple", "windows"] }`

Test: `{ app = "sublime_text" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Option-F3` | `ignore` | do nothing | frees the Linux find_all_under chord |
| `Ctrl-Cmd-G` | `Alt-F3` | find all under the cursor | also fires for a role-less Ctrl; Also matches a Ctrl with no role (gaps.md G3). |

### Sublime Text

Section: `editors.sublime` · Slot: `keymaps/45-editors.toml` · position 10

Context: `{ app = "@sublimes", context = "gui", feature = "macos_globals" }`

Test: `[{ app = "sublime_text", kbtype = "ibm", features_off = ["level3_left_alt"] }, { app = "sublime_text", features_off = ["level3_left_alt"] }]`

Every row whose input has Cmd here also fires for a role-less Ctrl (the source wrote them with a side-less Ctrl). Rows that map to `ignore` free a Linux default so its Mac chord can take over.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Shift-Option-1` | `ignore` | do nothing | frees Linux set_layout; With every feature on (the default), `level3.left-option` takes this combo first.; With every feature on (the default), `level3.left-option` takes this combo first. |
| `Option-Cmd-1` | `Alt-Shift-1` | single-column layout | Also matches a Ctrl with no role (gaps.md G3). |
| `Shift-Option-2` | `ignore` | do nothing | frees Linux set_layout; With every feature on (the default), `level3.left-option` takes this combo first.; With every feature on (the default), `level3.left-option` takes this combo first. |
| `Option-Cmd-2` | `Alt-Shift-2` | two-column layout | Also matches a Ctrl with no role (gaps.md G3). |
| `Shift-Option-Cmd-2` | `Alt-Shift-8` | two-row layout | Also matches a Ctrl with no role (gaps.md G3). |
| `Shift-Option-3` | `ignore` | do nothing | frees Linux set_layout; With every feature on (the default), `level3.left-option` takes this combo first.; With every feature on (the default), `level3.left-option` takes this combo first. |
| `Option-Cmd-3` | `Alt-Shift-3` | three-column layout | Also matches a Ctrl with no role (gaps.md G3). |
| `Shift-Option-Cmd-3` | `Alt-Shift-9` | three-row layout | Also matches a Ctrl with no role (gaps.md G3). |
| `Shift-Option-4` | `ignore` | do nothing | frees Linux set_layout; With every feature on (the default), `level3.left-option` takes this combo first.; With every feature on (the default), `level3.left-option` takes this combo first. |
| `Option-Cmd-4` | `Alt-Shift-4` | four-column layout | Also matches a Ctrl with no role (gaps.md G3). |
| `Shift-Option-5` | `ignore` | do nothing | frees Linux set_layout; With every feature on (the default), `level3.left-option` takes this combo first.; With every feature on (the default), `level3.left-option` takes this combo first. |
| `Shift-Option-Cmd-5` | `Alt-Shift-5` | grid layout | Also matches a Ctrl with no role (gaps.md G3). |
| `Shift-Option-8` | `ignore` | do nothing | frees Linux set_layout; With every feature on (the default), `level3.left-option` takes this combo first.; With every feature on (the default), `level3.left-option` takes this combo first. |
| `Shift-Option-9` | `ignore` | do nothing | frees Linux set_layout; With every feature on (the default), `level3.left-option` takes this combo first.; With every feature on (the default), `level3.left-option` takes this combo first. |
| `Ctrl-C` | `Ctrl-Pause` | cancel the build |  |
| `Option-C` | `ignore` | do nothing | frees toggle_case_sensitive; Shadowed under test 1 by `editors.sublime-cbk`.; With every feature on (the default), `level3.left-option` takes this combo first.; With every feature on (the default), `level3.left-option` takes this combo first. |
| `Option-Cmd-C` | `Alt-C` | toggle case-sensitive find | Also matches a Ctrl with no role (gaps.md G3). |
| `Ctrl-Shift-Down` | `Alt-Shift-Down` | add a cursor on the line below |  |
| `Ctrl-Option-Down` | `Ctrl-Shift-Down` | swap the line down |  |
| `Shift-Cmd-Down` | `ignore` | do nothing | frees Linux swap_line_down; Also matches a Ctrl with no role (gaps.md G3). |
| `Option-Cmd-Down` | `Ctrl-Down` | scroll one line down | Also matches a Ctrl with no role (gaps.md G3). |
| `Option-Cmd-E` | `Ctrl-Shift-H` | replace next | Also matches a Ctrl with no role (gaps.md G3). |
| `Ctrl-Cmd-F` | `F11` | toggle full screen |  |
| `Option-Cmd-F` | `Ctrl-H` | replace | Also matches a Ctrl with no role (gaps.md G3). |
| `F3` | `ignore` | do nothing | frees Linux find_next |
| `Shift-F3` | `ignore` | do nothing | frees Linux find_prev |
| `Option-F3` | `ignore` | do nothing | frees Linux find_all_under; Shadowed under test 2 by `editors.sublime-mac`. |
| `Cmd-F3` | `ignore` | do nothing | frees Linux find_under; Also matches a Ctrl with no role (gaps.md G3). |
| `Shift-Cmd-F3` | `ignore` | do nothing | frees Linux find_under_prev; Also matches a Ctrl with no role (gaps.md G3). |
| `F5` | `F9` | sort lines |  |
| `Ctrl-F5` | `Super-F9` | sort lines, case-sensitive |  |
| `F9` | `ignore` | do nothing | frees Linux sort_lines |
| `Ctrl-F9` | `ignore` | do nothing | frees case-sensitive sort |
| `Cmd-G` | `F3` | find next | Also matches a Ctrl with no role (gaps.md G3). |
| `Ctrl-Option-G` | `Ctrl-F3` | find under the cursor |  |
| `Ctrl-Cmd-G` | `Alt-F3` | find all under the cursor | Also matches a Ctrl with no role (gaps.md G3).; Shadowed under test 2 by `editors.sublime-mac`. |
| `Shift-Cmd-G` | `Shift-F3` | find previous | Also matches a Ctrl with no role (gaps.md G3). |
| `Ctrl-Shift-Option-G` | `Ctrl-Shift-F3` | find previous under the cursor |  |
| `Cmd-H` | `ignore` | do nothing | frees Linux replace; Also matches a Ctrl with no role (gaps.md G3). |
| `Shift-Cmd-H` | `ignore` | do nothing | frees Linux replace_next; Also matches a Ctrl with no role (gaps.md G3). |
| `Insert` | `ignore` | do nothing | frees toggle_overwrite |
| `Option-Cmd-Left` | `Ctrl-PageUp` | previous view | Also matches a Ctrl with no role (gaps.md G3). |
| `Shift-Cmd-LeftBrace` | `Ctrl-PageDown` | next view | Also matches a Ctrl with no role (gaps.md G3). |
| `Option-Cmd-O` | `Insert` | toggle overwrite | Also matches a Ctrl with no role (gaps.md G3). |
| `Cmd-PageDown` | `ignore` | do nothing | frees the Linux next_view chord; Also matches a Ctrl with no role (gaps.md G3). |
| `Cmd-PageUp` | `ignore` | do nothing | frees the Linux prev_view chord; Also matches a Ctrl with no role (gaps.md G3). |
| `Cmd-Pause` | `ignore` | do nothing | frees Linux cancel_build; Also matches a Ctrl with no role (gaps.md G3). |
| `Option-Cmd-Right` | `Ctrl-PageDown` | next view | Also matches a Ctrl with no role (gaps.md G3). |
| `Shift-Cmd-RightBrace` | `Ctrl-PageUp` | previous view | Also matches a Ctrl with no role (gaps.md G3). |
| `Ctrl-Shift-Up` | `Alt-Shift-Up` | add a cursor on the line above |  |
| `Ctrl-Option-Up` | `Ctrl-Shift-Up` | swap the line up |  |
| `Ctrl-Cmd-Up` | `Alt-O` | switch between header and source file | Also matches a Ctrl with no role (gaps.md G3). |
| `Shift-Cmd-Up` | `ignore` | do nothing | frees Linux swap_line_up; Also matches a Ctrl with no role (gaps.md G3). |
| `Option-Cmd-Up` | `Ctrl-Up` | scroll one line up | Also matches a Ctrl with no role (gaps.md G3). |
| `Option-Cmd-V` | `[Ctrl-K, Ctrl-V]` | paste from history | Also matches a Ctrl with no role (gaps.md G3). |
