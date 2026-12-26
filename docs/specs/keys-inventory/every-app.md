# Every app

Cmd-Dot, keyboard-type fixes, the shared table, the NumLock key and the emacs-style Ctrl keys. The desktop files sit between the keyboard-type fixes and the shared table. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Option word movement everywhere except VS Code and remotes

Section: `editors.wordwise` · Slot: `keymaps/45-editors.toml` · position 2

Context: `{ not_app = "@vscodes", context = ["gui", "terminal"] }`

Test: `{ app = "org.gnome.Calculator", features_off = ["level3_left_alt"] }`

No feature flag gates this. It is active in terminals too. It sits ahead of the dialog, terminal and general sections, so it wins there; VS Code has its own variant.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Shift-Option-G` | `Ctrl-Shift-G` | show source control (Ctrl-Shift-G) | With every feature on (the default), `level3.left-option` takes this combo first. |
| `Option-Left` | `Ctrl-Left` | move one word left |  |
| `Shift-Option-Left` | `Ctrl-Shift-Left` | select one word left |  |
| `Option-Right` | `Ctrl-Right` | move one word right |  |
| `Shift-Option-Right` | `Ctrl-Shift-Right` | select one word right |  |

### Cmd-Dot outside terminals

Section: `gui.cmd-dot` · Slot: `keymaps/70-gui-overrides.toml` · position 1

Context: `{ context = "gui", feature = "macos_globals" }`

Test: `{ app = "org.gnome.Calculator" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Dot` | `Esc` | cancel (Escape) | macOS uses Cmd-. as cancel; terminals send Ctrl-C instead |

### Chromebook and IBM keyboards: Option row fixes

Section: `gui.kbtype-cbk-ibm` · Slot: `keymaps/70-gui-overrides.toml` · position 2

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", kbtype = ["chromebook", "ibm"] }`

Test: `[{ app = "org.gnome.Calculator", kbtype = "ibm", features_off = ["level3_left_alt"] }, { kbtype = "ibm", features_off = ["level3_left_alt"], app = "gnome-terminal" }]`

On these keyboards Option sits where a Mac has Control, so Option-Tab is in-app tab switching.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LOption-Backspace` | `Ctrl-Backspace` | delete the word left of the cursor | left Option only; Shadowed under test 2 by `terminals.general`. |
| `ROption-Backspace` | `Delete` | forward delete | right Option acts as the Mac fn+Delete; Shadowed under test 2 by `terminals.general`. |
| `Option-Grave` | `[set(enter_rename=true), bind(Ctrl-Shift-Tab)]` | previous tab in the app; re-arms Enter-to-rename | With every feature on (the default), `level3.left-option` takes this combo first. |
| `Option-Tab` | `[set(enter_rename=true), bind(Ctrl-Tab)]` | next tab in the app; re-arms Enter-to-rename |  |
| `Shift-Option-Tab` | `[set(enter_rename=true), bind(Ctrl-Shift-Tab)]` | previous tab in the app; re-arms Enter-to-rename |  |

### Every keyboard except Chromebook: Ctrl-Tab and Option-Backspace

Section: `gui.kbtype-not-cbk` · Slot: `keymaps/70-gui-overrides.toml` · position 3

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", kbtype = ["apple", "windows", "ibm"] }`

Test: `[{ app = "org.gnome.Calculator" }, { app = "gnome-terminal" }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Option-Backspace` | `Ctrl-Backspace` | delete the word left of the cursor | Shadowed under test 2 by `terminals.general`. |

### Every keyboard except Chromebook: Ctrl-Tab and Option-Backspace (GUI apps only)

Section: `gui.kbtype-not-cbk.gui-only` · Slot: `keymaps/70-gui-overrides.toml` · position 4

Context: `{ context = "gui", feature = "macos_globals", kbtype = ["apple", "windows", "ibm"] }`

Test: `{ app = "org.gnome.Calculator" }`

Same source rule as the section above; these rows use the Ctrl role, which is physical Ctrl only in GUI apps.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-Tab` | `[set(enter_rename=true), bind(Ctrl-Tab)]` | next tab in the app; re-arms Enter-to-rename | physical Ctrl is Super in GUI apps |
| `Ctrl-Shift-Tab` | `[set(enter_rename=true), bind(Ctrl-Shift-Tab)]` | previous tab in the app; re-arms Enter-to-rename |  |

### Every app

Section: `gui.all-apps` · Slot: `keymaps/90-general-gui.toml` · position 1

Context: `{ context = ["gui", "terminal"], feature = "macos_globals" }`

Test: `[{ app = "org.gnome.Calculator" }, { app = "gnome-terminal" }]`

Active in terminals too (it only excludes remotes), after the terminal sections. Rows whose input uses the Ctrl role apply only in GUI apps, because physical Ctrl is a plain Ctrl in terminals; they are split into the next section.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Backspace` | `Ctrl-Shift-Backspace` | delete to the start of the line | Gecko and VS Code have their own rules; terminals send Ctrl-U; Shadowed under test 2 by `terminals.general`. |
| `Shift-Option-Backspace` | `Ctrl-Backspace` | delete the word left of the cursor |  |
| `Option-Delete` | `Ctrl-Delete` | delete the word right of the cursor | Shadowed under test 2 by `terminals.general`. |
| `Shift-Option-Delete` | `Ctrl-Delete` | delete the word right of the cursor |  |
| `Cmd-Down` | `Ctrl-End` | document end |  |
| `Shift-Cmd-Down` | `Ctrl-Shift-End` | select to document end |  |
| `ROption-Enter` | `Insert` | Insert | the Mac fn-style chord on the right Option |
| `Cmd-F3` | `Super-D` | show the desktop |  |
| `Cmd-Grave` | `[set(enter_rename=true), bind(Alt-Grave)]` | next window of the same app | re-arms Enter-to-rename |
| `Shift-Cmd-Grave` | `[set(enter_rename=true), bind(Alt-Shift-Grave)]` | previous window of the same app | re-arms Enter-to-rename |
| `Cmd-H` | `ignore` | do nothing | hide has no portable Linux chord; desktop sections supply minimize. A leaked Ctrl-H would fire Replace in VS Code |
| `Cmd-Left` | `Home` | line start |  |
| `Shift-Cmd-Left` | `Shift-Home` | select to line start | Shadowed under test 2 by `terminals.general`. |
| `Shift-Cmd-LeftBrace` | `Ctrl-PageUp` | previous tab |  |
| `Fn-NumLock` | `builtin(toggle_forced_numpad)` | turn forced numpad on or off | for Apple keyboards whose NumLock sits under Fn |
| `Option-NumLock` | `builtin(toggle_forced_numpad)` | turn forced numpad on or off | notifies the new state |
| `Cmd-Q` | `Alt-F4` | close the window (quit) | apps that really quit on Ctrl-Q get their own rule (browsers) |
| `Cmd-Right` | `End` | line end |  |
| `Shift-Cmd-Right` | `Shift-End` | select to line end | Shadowed under test 2 by `terminals.general`. |
| `Shift-Cmd-RightBrace` | `Ctrl-PageDown` | next tab |  |
| `Cmd-Space` | `[set(enter_rename=true), Alt-F1]` | open the application menu; re-arms Enter-to-rename | fallback for desktops without an override |
| `Option-Tab` | `ignore` | do nothing | Option must never open the window switcher |
| `Cmd-Tab` | `[set(enter_rename=true), bind(Alt-Tab)]` | app switcher; Alt stays held while Cmd is held | re-arms Enter-to-rename |
| `Shift-Cmd-Tab` | `[set(enter_rename=true), bind(Alt-Shift-Tab)]` | app switcher backwards | re-arms Enter-to-rename |
| `Cmd-Up` | `Ctrl-Home` | document start |  |
| `Shift-Cmd-Up` | `Ctrl-Shift-Home` | select to document start |  |

### NumLock key with forced numpad on

Section: `gui.numlock-forced` · Slot: `keymaps/90-general-gui.toml` · position 2

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", setting = { forced_numpad = true } }`

Test: `[{ app = "org.gnome.Calculator", setting = { forced_numpad = true } }, { setting = { forced_numpad = true }, app = "gnome-terminal" }]`

Part of the every-app rule (`gui.all-apps`). The setting is read at key time, so toggling it takes effect at once.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `NumLock` | `Esc` | Clear: sends Escape, as the Mac numpad Clear key does in Calculator |  |

### NumLock key with forced numpad off

Section: `gui.numlock-plain` · Slot: `keymaps/90-general-gui.toml` · position 3

Context: `{ context = ["gui", "terminal"], feature = "macos_globals", setting = { forced_numpad = false } }`

Test: `[{ app = "org.gnome.Calculator", setting = { forced_numpad = false } }, { setting = { forced_numpad = false }, app = "gnome-terminal" }]`

Part of the every-app rule (`gui.all-apps`). The setting is read at key time, so toggling it takes effect at once.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `NumLock` | `NumLock` | ordinary NumLock |  |

### Every app (GUI apps only)

Section: `gui.all-apps.gui-only` · Slot: `keymaps/90-general-gui.toml` · position 4

Context: `{ context = "gui", feature = "macos_globals" }`

Test: `{ app = "org.gnome.Calculator" }`

Same source rule as the section above; these rows use the Ctrl role, which is physical Ctrl only in GUI apps.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Ctrl-A` | `Home` | line start | emacs-style |
| `Ctrl-B` | `Left` | cursor left | emacs-style |
| `Ctrl-Backspace` | `Ctrl-Backspace` | delete the word left of the cursor |  |
| `Ctrl-D` | `Delete` | forward delete | emacs-style |
| `Ctrl-Delete` | `Ctrl-Delete` | delete the word right of the cursor |  |
| `Ctrl-E` | `End` | line end | emacs-style |
| `Ctrl-F` | `Right` | cursor right | emacs-style |
| `Ctrl-Cmd-F` | `Alt-F10` | toggle maximized |  |
| `Ctrl-Cmd-F1` | `Ctrl-Alt-F1` | switch to virtual console 1 | keeps the TTYs on their usual keys |
| `Ctrl-Cmd-F2` | `Ctrl-Alt-F2` | switch to virtual console 2 | keeps the TTYs on their usual keys |
| `Ctrl-Cmd-F3` | `Ctrl-Alt-F3` | switch to virtual console 3 | keeps the TTYs on their usual keys |
| `Ctrl-Cmd-F4` | `Ctrl-Alt-F4` | switch to virtual console 4 | keeps the TTYs on their usual keys |
| `Ctrl-Cmd-F5` | `Ctrl-Alt-F5` | switch to virtual console 5 | keeps the TTYs on their usual keys |
| `Ctrl-Cmd-F6` | `Ctrl-Alt-F6` | switch to virtual console 6 | keeps the TTYs on their usual keys |
| `Ctrl-Cmd-F7` | `Ctrl-Alt-F7` | switch to virtual console 7 | keeps the TTYs on their usual keys |
| `Ctrl-K` | `[Shift-End, Backspace]` | delete to the end of the line | emacs-style |
| `Ctrl-N` | `Down` | cursor down | emacs-style |
| `Ctrl-P` | `Up` | cursor up | emacs-style |
