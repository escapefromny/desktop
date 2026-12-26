# Modmaps and tap-and-hold keys

Key-for-key replacements and tap-and-hold keys, which run before roles
(keys.md, Pipeline). Notation is in [README.md](README.md); the first column
is the physical key and the second the modmap target. None of these applies
in `remote`, so every Context below has `context = ["gui", "terminal"]`
unless it names one. For a physical key, the first matching section wins.
Within a slot, tap-and-hold rules sit ahead of plain ones.

Tests press the physical key alone (tap) and, for a tap-and-hold key or a
target that is a role or a raw modifier, hold it past the multipurpose
timeout and press the probe key `F5` (README.md, Probe key).

## Hardware fixes

### Media keys on the navigation cluster

Section: `modmaps.media-arrows` · Slot: `modmaps/10-hardware.toml` · position 1

Context: `{ context = ["gui", "terminal"], setting = { media_arrows_fix = true } }`

Test: `{ app = "org.gnome.Calculator", setting = { media_arrows_fix = true } }`

Some compact keyboards send media keys from the keys where a Mac keyboard
has Home, End and paging.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `NextSong` | `key(End)` | End |  |
| `PlayPause` | `key(PageUp)` | PageUp |  |
| `PreviousSong` | `key(Home)` | Home |  |
| `StopCd` | `key(PageDown)` | PageDown |  |

### Numpad always types numbers

Section: `modmaps.forced-numpad` · Slot: `modmaps/10-hardware.toml` · position 2

Context: `{ context = ["gui", "terminal"], setting = { forced_numpad = true }, not_device = "razer razer naga x" }`

Test: `{ app = "org.gnome.Calculator" }`

A Mac numpad has no NumLock: its keys are always digits. The NumLock key
becomes Clear (see every-app.md, NumLock sections) and Option-NumLock
turns the feature off. The excluded device is a gaming mouse whose side
buttons report keypad keys (settings.md, Keypad exclusion).

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Kp0` | `key(0)` | 0 |  |
| `Kp1` | `key(1)` | 1 |  |
| `Kp2` | `key(2)` | 2 |  |
| `Kp3` | `key(3)` | 3 |  |
| `Kp4` | `key(4)` | 4 |  |
| `Kp5` | `key(5)` | 5 |  |
| `Kp6` | `key(6)` | 6 |  |
| `Kp7` | `key(7)` | 7 |  |
| `Kp8` | `key(8)` | 8 |  |
| `Kp9` | `key(9)` | 9 |  |
| `KpDot` | `key(Dot)` | . |  |
| `KpEnter` | `key(Enter)` | Enter |  |

Keypad operators (`KpPlus`, `KpMinus`, `KpAsterisk`, `KpSlash`) are not
replaced.

### Numpad navigation with NumLock off

Section: `modmaps.numpad-nav` · Slot: `modmaps/10-hardware.toml` · position 3

Context: `{ context = ["gui", "terminal"], setting = { forced_numpad = false }, numlock = false, not_device = "razer razer naga x" }`

Test: `{ app = "org.gnome.Calculator", setting = { forced_numpad = false } }`

Some GTK 3 apps ignore the keypad's own navigation keys, so with NumLock off
they are sent as the ordinary navigation keys.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Kp0` | `key(Insert)` | Insert |  |
| `Kp1` | `key(End)` | End |  |
| `Kp2` | `key(Down)` | Down |  |
| `Kp3` | `key(PageDown)` | PageDown |  |
| `Kp4` | `key(Left)` | Left |  |
| `Kp6` | `key(Right)` | Right |  |
| `Kp7` | `key(Home)` | Home |  |
| `Kp8` | `key(Up)` | Up |  |
| `Kp9` | `key(PageUp)` | PageUp |  |
| `KpDot` | `key(Delete)` | Delete |  |
| `KpEnter` | `key(Enter)` | Enter |  |

## Tap-and-hold keys

Each resolves on release or after the multipurpose timeout (1 s).

### Enter holds as Cmd

Section: `modmaps.enter-cmd` · Slot: `modmaps/20-multipurpose.toml` · position 1

Context: `{ context = ["gui", "terminal"], setting = { enter_is_cmd = true } }`

Test: `{ app = "org.gnome.Calculator", setting = { enter_is_cmd = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Enter` | `multipurpose(tap=Enter, hold=role(Cmd))` | tap Enter, hold Cmd | a Cmd under the right little finger |

## CapsLock modes with a tap action

One section per `capslock_mode` value; all are off under the default
`caps`, which leaves CapsLock alone.

### CapsLock taps as CapsLock, holds as Cmd

Section: `modmaps.caps-and-cmd` · Slot: `modmaps/20-multipurpose.toml` · position 2

Context: `{ context = ["gui", "terminal"], kbtype = ["apple", "windows", "ibm"], setting = { capslock_mode = "caps_and_cmd" } }`

Test: `{ app = "org.gnome.Calculator", setting = { capslock_mode = "caps_and_cmd" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `CapsLock` | `multipurpose(tap=CapsLock, hold=role(Cmd))` | tap CapsLock, hold Cmd | not on Chromebook keyboards, which have no CapsLock key |

### CapsLock taps as Escape, holds as Cmd

Section: `modmaps.esc-and-cmd` · Slot: `modmaps/20-multipurpose.toml` · position 3

Context: `{ context = ["gui", "terminal"], kbtype = ["apple", "windows", "ibm"], setting = { capslock_mode = "esc_and_cmd" } }`

Test: `{ app = "org.gnome.Calculator", setting = { capslock_mode = "esc_and_cmd" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `CapsLock` | `multipurpose(tap=Esc, hold=role(Cmd))` | tap Escape, hold Cmd |  |

### Chromebook Search taps as Escape, holds as Cmd

Section: `modmaps.esc-and-cmd-chromebook` · Slot: `modmaps/20-multipurpose.toml` · position 4

Context: `{ context = ["gui", "terminal"], kbtype = "chromebook", setting = { capslock_mode = "esc_and_cmd" } }`

Test: `{ app = "org.gnome.Calculator", kbtype = "chromebook", setting = { capslock_mode = "esc_and_cmd" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LeftMeta` | `multipurpose(tap=Esc, hold=role(Cmd))` | tap Escape, hold Cmd | the Search key is where CapsLock would be |

### CapsLock taps as Escape, holds as a plain Ctrl

Section: `modmaps.esc-and-lctrl` · Slot: `modmaps/20-multipurpose.toml` · position 5

Context: `{ context = ["gui", "terminal"], kbtype = ["apple", "windows"], setting = { capslock_mode = "esc_and_lctrl" } }`

Test: `[{ app = "org.gnome.Calculator", setting = { capslock_mode = "esc_and_lctrl" } }, { app = "gnome-terminal", setting = { capslock_mode = "esc_and_lctrl" } }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `CapsLock` | `multipurpose(tap=Esc, hold=raw(LeftCtrl))` | tap Escape; hold a plain Linux Ctrl in GUI apps (CapsLock+C sends Ctrl-C), the Ctrl role in terminals | a role-less Ctrl in GUI apps is gaps.md G3; Left Ctrl itself is unchanged |

### CapsLock taps as Escape, holds as the Ctrl role

Section: `modmaps.esc-and-lctrl-role-swap` · Slot: `modmaps/20-multipurpose.toml` · position 6

Context: `{ context = ["gui", "terminal"], kbtype = ["apple", "windows"], setting = { capslock_mode = "esc_and_lctrl_role_swap" } }`

Test: `[{ app = "org.gnome.Calculator", setting = { capslock_mode = "esc_and_lctrl_role_swap" } }, { app = "gnome-terminal", setting = { capslock_mode = "esc_and_lctrl_role_swap" } }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `CapsLock` | `multipurpose(tap=Esc, hold=role(Ctrl))` | tap Escape, hold the Ctrl role (Super in GUI apps, Ctrl in terminals) | Left Ctrl becomes CapsLock (`modmaps.lctrl-to-caps`) |

## Other tap-and-hold keys

### AltGr on the Menu key

Section: `modmaps.altgr-menu` · Slot: `modmaps/20-multipurpose.toml` · position 7

Context: `{ context = ["gui", "terminal"], setting = { altgr_on_menu_key = true } }`

Test: `{ app = "org.gnome.Calculator" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Compose` | `multipurpose(tap=Compose, hold=role(ROption))` | tap Menu, hold right Option (emitted as Right Alt) | level-3 characters on keyboards whose Right Alt is taken by Cmd (gaps.md G2) |

## Left Cmd or Left Option taps as Super

Tap sends a literal Super key, not the Ctrl role (gaps.md G4); hold is the
key's normal role.

### Apple keyboard: Left Cmd

Section: `modmaps.lcmd-tap-super-apple` · Slot: `modmaps/20-multipurpose.toml` · position 8

Context: `{ context = ["gui", "terminal"], kbtype = "apple", setting = { l_cmd_tap_is_super = true } }`

Test: `{ app = "org.gnome.Calculator", setting = { l_cmd_tap_is_super = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LeftMeta` | `multipurpose(tap=LeftMeta, hold=role(Cmd))` | tap opens the overview, hold is Cmd |  |

### Apple keyboard: Left Option

Section: `modmaps.lopt-tap-super-apple` · Slot: `modmaps/20-multipurpose.toml` · position 9

Context: `{ context = ["gui", "terminal"], kbtype = "apple", setting = { l_opt_tap_is_super = true } }`

Test: `{ app = "org.gnome.Calculator", setting = { l_opt_tap_is_super = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LeftAlt` | `multipurpose(tap=LeftMeta, hold=role(Option))` | tap opens the overview, hold is Option |  |

### Windows keyboard: Left Cmd (the Alt key)

Section: `modmaps.lcmd-tap-super-windows` · Slot: `modmaps/20-multipurpose.toml` · position 10

Context: `{ context = ["gui", "terminal"], kbtype = "windows", setting = { l_cmd_tap_is_super = true } }`

Test: `{ app = "org.gnome.Calculator", kbtype = "windows", setting = { l_cmd_tap_is_super = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LeftAlt` | `multipurpose(tap=LeftMeta, hold=role(Cmd))` | tap opens the overview, hold is Cmd |  |

### Windows keyboard: Left Option (the Windows key)

Section: `modmaps.lopt-tap-super-windows` · Slot: `modmaps/20-multipurpose.toml` · position 11

Context: `{ context = ["gui", "terminal"], kbtype = "windows", setting = { l_opt_tap_is_super = true } }`

Test: `{ app = "org.gnome.Calculator", kbtype = "windows", setting = { l_opt_tap_is_super = true } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LeftMeta` | `multipurpose(tap=LeftMeta, hold=role(Option))` | tap opens the overview, hold is Option |  |

## CapsLock modes without a tap action

### Left Ctrl becomes CapsLock

Section: `modmaps.lctrl-to-caps` · Slot: `modmaps/30-capslock.toml` · position 1

Context: `{ context = ["gui", "terminal"], kbtype = ["apple", "windows"], setting = { capslock_mode = ["esc_and_lctrl_role_swap", "lctrl_role_swap"] } }`

Test: `{ app = "org.gnome.Calculator", setting = { capslock_mode = "lctrl_role_swap" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LeftCtrl` | `key(CapsLock)` | CapsLock | the two keys trade places (a list value under `setting` is gaps.md G13) |

### CapsLock becomes the Ctrl role

Section: `modmaps.lctrl-role-swap` · Slot: `modmaps/30-capslock.toml` · position 2

Context: `{ context = ["gui", "terminal"], kbtype = ["apple", "windows"], setting = { capslock_mode = "lctrl_role_swap" } }`

Test: `[{ app = "org.gnome.Calculator", setting = { capslock_mode = "lctrl_role_swap" } }, { app = "gnome-terminal", setting = { capslock_mode = "lctrl_role_swap" } }]`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `CapsLock` | `role(Ctrl)` | the Ctrl role (Super in GUI apps, Ctrl in terminals) |  |

### CapsLock becomes Cmd

Section: `modmaps.caps-cmd` · Slot: `modmaps/30-capslock.toml` · position 3

Context: `{ context = "gui", kbtype = ["apple", "windows", "ibm"], setting = { capslock_mode = "cmd" } }`

Test: `{ app = "org.gnome.Calculator", setting = { capslock_mode = "cmd" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `CapsLock` | `role(Cmd)` | Cmd |  |

### Chromebook Search becomes Cmd

Section: `modmaps.caps-cmd-chromebook` · Slot: `modmaps/30-capslock.toml` · position 4

Context: `{ context = "gui", kbtype = "chromebook", setting = { capslock_mode = "cmd" } }`

Test: `{ app = "org.gnome.Calculator", kbtype = "chromebook", setting = { capslock_mode = "cmd" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LeftMeta` | `role(Cmd)` | Cmd | the Search key |

### CapsLock becomes Cmd in terminals

Section: `modmaps.caps-cmd-terminal` · Slot: `modmaps/30-capslock.toml` · position 5

Context: `{ context = "terminal", kbtype = ["apple", "windows"], setting = { capslock_mode = "cmd" } }`

Test: `{ app = "gnome-terminal", setting = { capslock_mode = "cmd" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `CapsLock` | `role(Cmd)` | Cmd | In IBM and Chromebook terminals this mode does nothing; their CapsLock or Search key keeps its terminal role (roles.md). |
