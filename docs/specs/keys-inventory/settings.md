# Settings, timing and environment

Values the defaults need outside keymaps and modmaps.

## Timeouts and pacing

| Setting | Value | Why |
|---|---|---|
| `suspend` (global) | 0 s | instant modifiers for games and drawing apps |
| `suspend` for `@browsers_firefox` | 1 s | Gecko focuses its menu bar on a bare Alt press and release |
| `suspend` for `@vscodes` | 1 s | Electron does the same |
| `multipurpose` | 1 s | tap-and-hold keys (modmaps.md) |
| `tap_interval` | 0.25 s | keymapper default; the config does not set it |
| `min_tap_delay` | 0.07 s | keymapper default; the config does not set it |
| `throttle.pre_ms` | 8 | |
| `throttle.post_ms` | 12 | |

The two suspend overrides are per-app timeouts (keys.md, Features and
settings). Tests: `settings/suspend-firefox`: in `firefox`, Option held
alone for 0.5 s and released emits nothing before the release;
`settings/suspend-global`: in `org.gnome.Calculator` it is emitted at once.

## Device selection

Both the include and exclude lists are empty, so every keyboard is grabbed
(cabbie keeps virtual devices out by default, README.md D2). The keymapper's
layout-correction option is present and switched off; it has no cabbie
equivalent and needs none.

## Keypad exclusion

`modmaps.forced-numpad` and `modmaps.numpad-nav` skip a gaming mouse whose
side buttons report keypad keys (`not_device = "razer razer naga x"`). In
the source that device is the one shipped entry of a user-extensible keypad
exclusion list tested only by those two modmaps; keys.md's
`devices.keypad_exclude` is that list, with no default entry. Parity: the
device is skipped by both modmaps by default (the Contexts' `not_device`
does it, so it need not also be listed in `keypad_exclude`), and so is any
device the user adds to `devices.keypad_exclude`.

Tests: `modmaps/keypad-exclude`: with `forced_numpad` on, Kp1 stays `Kp1` on
`Razer Razer Naga X` and on a test device named in `devices.keypad_exclude`,
and is `1` on any other device.

## Keyboard type

Resolved per device and cached, in this order:

1. `kbtype_override`, when it names a type.
2. A per-device entry (`devices.override`). The source ships one live entry,
   `Keychron Keychron K3` as Apple, plus an example entry under an invented
   device name that never matches. cabbie ships the live entry too
   (keys-defaults.md, Device entries); it has no effect under
   `pc_layout = "label"`.
3. Name patterns, tried by type in the order IBM, Chromebook, Windows,
   Apple. Each pattern is matched case-insensitively anywhere in the device
   name, with each space standing for any run of characters. In cabbie's
   anchored form:

   | Type | Patterns |
   |---|---|
   | `apple` | `.*griffin.*technology,.*inc..*imate,.*usb.*to.*adb.*adaptor.*`, `.*hp.*touchpad.*wireless.*keyboard.*`, `.*magic.*keyboard.*`, `.*magic.*keyboard.*with.*numeric.*keypad.*`, `.*mitsumi.*electric.*apple.*extended.*usb.*keyboard.*`, `.*mx.*keys.*mac.*keyboard.*`, `.*usb.*to.*adb.*adapt.*` |
   | `chromebook` | `.*google.*keyboard.*` |
   | `ibm` | `.*ibm.*enhanced.*101/102-key.*keyboard.*`, `.*ibm.*model.*f.*`, `.*ibm.*model.*m.*`, `.*ibm.*rapid.*access.*keyboard.*`, `.*ibm.*space.*saver.*ii.*` |
   | `windows` | `.*at.*translated.*set.*2.*keyboard.*` |

4. The words `ibm`, `chromebook`, `windows` or `apple` anywhere in the name,
   tried in that order.
5. Otherwise `windows` in the source. cabbie's step 5 is `pc_layout`
   (keys.md, Devices). keys.md's step 3 has no Windows list, so under
   `pc_layout = "label"` the `windows` pattern is not used and a laptop
   keyboard falls through to step 5 (`apple`); under `"position"` the
   pattern and step 5 both give `windows`.

These patterns are not part of the config vocabulary: keyboard-type
resolution belongs to the device layer (keys.md, Devices), so this test runs
against that layer's type resolver with its shipped patterns, not against a
`cabbie test` context.

Tests: `settings/kbtype-names`, one case per pattern. The sample name for a
pattern is the pattern with each `.*` replaced by one space and the ends
trimmed (for example `magic keyboard`, `ibm model m`,
`at translated set 2 keyboard`). Each sample, with no override set,
resolves to the pattern's type, except the `windows` sample, which resolves
to `apple` under `pc_layout = "label"` and to `windows` under `"position"`.
`Keychron Keychron K3` resolves to `apple` under both layouts with the
shipped `devices.override` entry (step 2). With that entry removed it
still resolves to `apple` under `"label"` (step 5) and to `windows` under
`"position"` (gaps.md S8).

## Desktop, version and distro

Only the values some rule tests are listed.

`desktop` comes from the first `:`-separated entry of
`XDG_CURRENT_DESKTOP` (falling back to `XDG_SESSION_DESKTOP`, then
`DESKTOP_SESSION`). Anything containing `unity` is `unity`. Otherwise the
entry is matched case-insensitively, anywhere in the string:

| Entry contains | `desktop` |
|---|---|
| `anduinos`, `gnome`, `ubuntu`, `zorin` | `gnome` |
| `budgie` | `budgie` |
| `cinnamon` | `cinnamon` |
| `cosmic` | `cosmic` |
| `dde` | `dde` |
| `deepin` | `deepin` |
| `enlightenment` | `enlightenment` |
| `hyprland` | `hyprland` |
| `icewm` | `icewm` |
| `kde`, `plasma` | `kde` |
| `mate` | `mate` |
| `miracle-wm` | `miracle-wm` |
| `nebide` | `nebide` |
| `pantheon` | `pantheon` |
| `pop` | `pop` |
| `sway` | `sway` |
| `default`, `trinity` | `trinity` |
| `xfce` | `xfce` |

Where an entry contains two of these, the source takes the first in its own
fixed order; the cases that matter are `ubuntu` versus `unity` (handled
above) and `gnome` versus `ubuntu` (both give `gnome`). When a Wayfire
socket is present the desktop is `wayfire`, or `nebide` when the Wayfire
config path names it.

`desktop_version` is the major version: for GNOME from `gnome-shell
--version` (so `3`, `40` … `44` are "older than 45"), for KDE from
`KDE_SESSION_VERSION`.

`distro` is `/etc/os-release`'s `ID` (falling back to `NAME`, then
`PRETTY_NAME`, then `/etc/lsb-release`), normalized where it matches one of
these case-insensitively: `debian.*` → `debian`, `fedora.*` → `fedora`,
`kde.*neon` → `neon`, `linux.*mint` → `mint`, `manjaro` → `manjaro`,
`red.*hat.*` → `rhel`, `rocky.*` → `rocky`, `ubuntu` → `ubuntu`, `zorin.*`
→ `zorin`. Otherwise the ID is used as is, which gives `almalinux`, `pop`
and `rhel` from their own IDs.

Tests: `settings/desktop-values`: `ubuntu:GNOME` → `gnome`, `KDE` → `kde`,
`X-Cinnamon` → `cinnamon`, `Unity:Unity7` → `unity`; `ID=linuxmint` →
`mint`, `ID=pop` → `pop`.

## Special keys

| Key | Effect | Why |
|---|---|---|
| `F15` | writes a diagnostics dump to the log | no keys.md equivalent (gaps.md G12) |
| `F16` | emergency release, as keys.md, Lifecycle | |

`NumLock` and its Option and Fn forms are keymap rows, in every-app.md.
