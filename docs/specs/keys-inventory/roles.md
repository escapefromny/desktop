# Roles per keyboard type

Which physical modifier key carries which role, for each keyboard type and
context. These are the role tables of keys.md, Roles, written out in full,
including the cases where a key's role changes between GUI apps and
terminals, and the `multi_lang` cases. Notation is in
[README.md](README.md); the first column is the physical key and the second
the role it gets. All sections are in slot `modmaps/40-roles.toml` and none
applies in `remote`, where roles are off.

Role default outputs (keys.md): Cmd sends Ctrl, Option sends Alt, Ctrl sends
Super in GUI apps and Ctrl in terminals. With `multi_lang` off, `RCmd`,
`ROption` and `RCtrl` act like `Cmd`, `Option` and `Ctrl`.

Tests: for each row, hold the physical key, press the probe key `F5`
(README.md, Probe key), and check the output chord, for example Apple GUI
LeftMeta+F5 → `Ctrl-F5`, LeftCtrl+F5 → `Super-F5`; Apple terminal
LeftCtrl+F5 → `Ctrl-F5`. A `raw(KEY)` target gives KEY plus F5.

## Apple keyboards

### Apple keyboard in GUI apps

Section: `roles.apple.gui` · Slot: `modmaps/40-roles.toml` · position 1

Context: `{ kbtype = "apple", context = "gui" }`

Test: `{ app = "org.gnome.Calculator" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LeftMeta` | `role(Cmd)` | Cmd | While `l_cmd_tap_is_super` is on, modmaps.md's tap-and-hold rule owns this key instead. |
| `RightMeta` | `role(RCmd)` | right Cmd | `multi_lang` off only; see the next section. |
| `LeftAlt` | `role(Option)` | Option | While `l_opt_tap_is_super` is on, modmaps.md's tap-and-hold rule owns this key. |
| `RightAlt` | `role(ROption)` | right Option | Emitted as the Right Alt key whatever `multi_lang` is, so a layout with a level-3 shift on Right Alt gets AltGr from it (gaps.md G2). |
| `LeftCtrl` | `role(Ctrl)` | Ctrl (sends Super) | puts GNOME's Super shortcuts where a Mac has Control |
| `RightCtrl` | `role(RCtrl)` | right Ctrl | `multi_lang` off only. |

### Apple keyboard in GUI apps, `multi_lang` on

Section: `roles.apple.gui-multi-lang` · Slot: `modmaps/40-roles.toml` · position 2

Context: `{ kbtype = "apple", context = "gui", setting = { multi_lang = true } }`

Test: `{ app = "org.gnome.Calculator", setting = { multi_lang = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `RightMeta` | `raw(RightMeta)` | Super; rows written for the Ctrl role also fire for it | the source leaves the key unmapped, and its GUI rules read Super as Ctrl (gaps.md G11) |
| `RightCtrl` | `raw(RightCtrl)` | Ctrl; rows written for Cmd also fire for it | unmapped in the source, where Right Ctrl is how Cmd is spelled (gaps.md G11) |

### Apple keyboard in terminals

Section: `roles.apple.terminal` · Slot: `modmaps/40-roles.toml` · position 3

Context: `{ kbtype = "apple", context = "terminal" }`

Test: `{ app = "gnome-terminal" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LeftMeta` | `role(Cmd)` | Cmd (sends Ctrl) | Unless `l_cmd_tap_is_super` is on. Terminal rules add Shift where the terminal needs it. |
| `RightMeta` | `role(RCmd)` | right Cmd | `multi_lang` off only. |
| `LeftAlt` | `role(Option)` | Option |  |
| `RightAlt` | `role(ROption)` | right Option | as in GUI apps |
| `LeftCtrl` | `role(Ctrl)` | Ctrl (sends Ctrl) | ^C, ^R and friends work unchanged |
| `RightCtrl` | `role(RCtrl)` | right Ctrl (sends Ctrl) | `multi_lang` off only. |

### Apple keyboard in terminals, `multi_lang` on

Section: `roles.apple.terminal-multi-lang` · Slot: `modmaps/40-roles.toml` · position 4

Context: `{ kbtype = "apple", context = "terminal", setting = { multi_lang = true } }`

Test: `{ app = "gnome-terminal", setting = { multi_lang = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `RightMeta` | `raw(RightMeta)` | Super, matching no terminal row | gaps.md G11 |
| `RightCtrl` | `raw(RightCtrl)` | Ctrl; rows written for Cmd also fire for it | gaps.md G11 |

## Windows keyboards (by position)

Only with `pc_layout = "position"` or a forced `windows` type (README.md,
D1). Under cabbie's default these keyboards use the Apple tables.

### Windows keyboard in GUI apps

Section: `roles.windows.gui` · Slot: `modmaps/40-roles.toml` · position 5

Context: `{ kbtype = "windows", context = "gui" }`

Test: `{ app = "org.gnome.Calculator", kbtype = "windows" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LeftAlt` | `role(Cmd)` | Cmd | Alt sits where a Mac's Cmd is. Unless `l_cmd_tap_is_super` is on. |
| `RightAlt` | `role(RCmd)` | right Cmd | `multi_lang` off only. |
| `LeftMeta` | `role(Option)` | Option | Unless `l_opt_tap_is_super` is on. |
| `RightMeta` | `role(ROption)` | right Option | `multi_lang` off only. |
| `LeftCtrl` | `role(Ctrl)` | Ctrl (sends Super) |  |
| `RightCtrl` | `role(RCtrl)` | right Ctrl | `multi_lang` off only. |

### Windows keyboard in GUI apps, `multi_lang` on

Section: `roles.windows.gui-multi-lang` · Slot: `modmaps/40-roles.toml` · position 6

Context: `{ kbtype = "windows", context = "gui", setting = { multi_lang = true } }`

Test: `{ app = "org.gnome.Calculator", kbtype = "windows", setting = { multi_lang = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `RightAlt` | `role(ROption)` | right Option, emitted as Right Alt (AltGr) | level-3 characters |
| `RightMeta` | `raw(RightMeta)` | Super; Ctrl-role rows also fire for it | gaps.md G11 |
| `RightCtrl` | `raw(RightCtrl)` | Ctrl; Cmd rows also fire for it | gaps.md G11 |

### Windows keyboard in terminals

Section: `roles.windows.terminal` · Slot: `modmaps/40-roles.toml` · position 7

Context: `{ kbtype = "windows", context = "terminal" }`

Test: `{ app = "gnome-terminal", kbtype = "windows" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LeftAlt` | `role(Cmd)` | Cmd | Unless `l_cmd_tap_is_super` is on. |
| `RightAlt` | `role(RCmd)` | right Cmd | `multi_lang` off only. |
| `LeftMeta` | `role(Option)` | Option | Unless `l_opt_tap_is_super` is on. |
| `RightMeta` | `role(ROption)` | right Option | `multi_lang` off only. |
| `LeftCtrl` | `role(Ctrl)` | Ctrl (sends Ctrl) |  |
| `RightCtrl` | `role(RCtrl)` | right Ctrl (sends Ctrl) | `multi_lang` off only. |

### Windows keyboard in terminals, `multi_lang` on

Section: `roles.windows.terminal-multi-lang` · Slot: `modmaps/40-roles.toml` · position 8

Context: `{ kbtype = "windows", context = "terminal", setting = { multi_lang = true } }`

Test: `{ app = "gnome-terminal", kbtype = "windows", setting = { multi_lang = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `RightAlt` | `role(ROption)` | right Option, emitted as Right Alt (AltGr) |  |
| `RightMeta` | `raw(RightMeta)` | Super, matching no terminal row | gaps.md G11 |
| `RightCtrl` | `raw(RightCtrl)` | Ctrl; Cmd rows also fire for it | gaps.md G11 |

## IBM keyboards

Left Ctrl sits where a Mac's Option is, and CapsLock where its Control is.
The Ctrl and Option roles swap places between GUI apps and terminals, so
terminals keep a real Ctrl on the key labelled Ctrl.

### IBM keyboard in GUI apps

Section: `roles.ibm.gui` · Slot: `modmaps/40-roles.toml` · position 9

Context: `{ kbtype = "ibm", context = "gui" }`

Test: `{ app = "org.gnome.Calculator", kbtype = "ibm" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `CapsLock` | `role(Ctrl)` | Ctrl (sends Super) |  |
| `LeftCtrl` | `role(Option)` | Option |  |
| `LeftAlt` | `role(Cmd)` | Cmd |  |
| `RightAlt` | `role(RCmd)` | right Cmd | `multi_lang` off only. |
| `RightCtrl` | `role(ROption)` | right Option | `multi_lang` off only. |
| `LeftMeta` | `raw(LeftMeta)` | Super; Ctrl-role rows also fire for it | unmapped in the source (gaps.md G11) |

### IBM keyboard in GUI apps, `multi_lang` on

Section: `roles.ibm.gui-multi-lang` · Slot: `modmaps/40-roles.toml` · position 10

Context: `{ kbtype = "ibm", context = "gui", setting = { multi_lang = true } }`

Test: `{ app = "org.gnome.Calculator", kbtype = "ibm", setting = { multi_lang = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `RightAlt` | `role(ROption)` | right Option, emitted as Right Alt (AltGr) |  |
| `RightCtrl` | `raw(RightCtrl)` | Ctrl; Cmd rows also fire for it | gaps.md G11 |

### IBM keyboard in terminals

Section: `roles.ibm.terminal` · Slot: `modmaps/40-roles.toml` · position 11

Context: `{ kbtype = "ibm", context = "terminal" }`

Test: `{ app = "gnome-terminal", kbtype = "ibm" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `CapsLock` | `role(Option)` | Option | swapped with Left Ctrl so the Ctrl key stays a real Ctrl here |
| `LeftCtrl` | `role(Ctrl)` | Ctrl (sends Ctrl) |  |
| `LeftAlt` | `role(Cmd)` | Cmd |  |
| `RightAlt` | `role(RCmd)` | right Cmd | `multi_lang` off only. |
| `RightCtrl` | `role(ROption)` | right Option | whatever `multi_lang` is (in GUI apps only when it is off) |

### IBM keyboard in terminals, `multi_lang` on

Section: `roles.ibm.terminal-multi-lang` · Slot: `modmaps/40-roles.toml` · position 12

Context: `{ kbtype = "ibm", context = "terminal", setting = { multi_lang = true } }`

Test: `{ app = "gnome-terminal", kbtype = "ibm", setting = { multi_lang = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `RightAlt` | `role(ROption)` | right Option, emitted as Right Alt (AltGr) |  |

## Chromebook keyboards

The Search key (`LeftMeta`) sits where a Mac's Control is. Like IBM, the
Ctrl and Option roles swap between GUI apps and terminals.

### Chromebook keyboard in GUI apps

Section: `roles.chromebook.gui` · Slot: `modmaps/40-roles.toml` · position 13

Context: `{ kbtype = "chromebook", context = "gui" }`

Test: `{ app = "org.gnome.Calculator", kbtype = "chromebook" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LeftMeta` | `role(Ctrl)` | Ctrl (sends Super) | the Search key |
| `LeftCtrl` | `role(Option)` | Option |  |
| `LeftAlt` | `role(Cmd)` | Cmd |  |
| `RightAlt` | `role(RCmd)` | right Cmd | `multi_lang` off only. |
| `RightCtrl` | `role(ROption)` | right Option | `multi_lang` off only. |

### Chromebook keyboard in GUI apps, `multi_lang` on

Section: `roles.chromebook.gui-multi-lang` · Slot: `modmaps/40-roles.toml` · position 14

Context: `{ kbtype = "chromebook", context = "gui", setting = { multi_lang = true } }`

Test: `{ app = "org.gnome.Calculator", kbtype = "chromebook", setting = { multi_lang = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `RightAlt` | `role(ROption)` | right Option, emitted as Right Alt (AltGr) |  |
| `RightCtrl` | `raw(RightCtrl)` | Ctrl; Cmd rows also fire for it | gaps.md G11 |

### Chromebook keyboard in terminals

Section: `roles.chromebook.terminal` · Slot: `modmaps/40-roles.toml` · position 15

Context: `{ kbtype = "chromebook", context = "terminal" }`

Test: `{ app = "gnome-terminal", kbtype = "chromebook" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LeftMeta` | `role(Option)` | Option | the Search key; swapped with Left Ctrl in terminals |
| `LeftCtrl` | `role(Ctrl)` | Ctrl (sends Ctrl) |  |
| `LeftAlt` | `role(Cmd)` | Cmd |  |
| `RightAlt` | `role(RCmd)` | right Cmd | `multi_lang` off only. |
| `RightCtrl` | `role(ROption)` | right Option | whatever `multi_lang` is |

### Chromebook keyboard in terminals, `multi_lang` on

Section: `roles.chromebook.terminal-multi-lang` · Slot: `modmaps/40-roles.toml` · position 16

Context: `{ kbtype = "chromebook", context = "terminal", setting = { multi_lang = true } }`

Test: `{ app = "gnome-terminal", kbtype = "chromebook", setting = { multi_lang = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `RightAlt` | `role(ROption)` | right Option, emitted as Right Alt (AltGr) |  |
