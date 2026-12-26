# Spec: Mac keyboard remapping (cabbie)

Status: accepted
Owner: Brandon Sneed
Version: 0.1.0 (pre-release)
Companion: [keys-defaults.md](keys-defaults.md) (the shipped keymaps)

## Summary

`cabbie` lets a Mac-layout keyboard on Linux behave the way Mac muscle memory
expects. It replaces Toshy, and it reaches functional parity with Toshy's
default config: every keymap, modmap, feature toggle and per-app fix that
Toshy ships for GNOME is ported, with the intentional divergences listed in
the defaults spec.

It is a small Rust daemon. It grabs physical keyboards through evdev and
emits rewritten events on uinput. It learns the focused window (app id, class
and title) from a shell-side focus source over D-Bus; the first focus source
is the EscapeFromNY GNOME extension. All behavior lives in TOML data files.
Nothing in the config executes.

The parity baseline is Toshy config `20260726` as installed on buildserver
(`toshy_config.py`, sha256 prefix `d3d485d8134ed4a0`), running on xwaykeyz
1.25.0.

Goals, measured against Toshy:

- One process and one systemd user unit. Toshy runs two units, bash wrappers,
  a tray and about 115 MB of RSS.
- Config is data. There are no slice marks, and upgrades never rewrite user
  files.
- Virtual input devices are never grabbed by default. Toshy fights RustDesk's
  uinput keyboard for EBUSY on every boot.
- No third-party focus extension.
- No Tokio.

## Behavior

### Roles: how cabbie reads a keyboard

Keymaps are written in Mac terms. Each physical modifier key is assigned a
**role**: `Cmd`, `Option`, `Ctrl`, `Shift` and `Fn`. In a keymap combo, a
role name matches the key on either side. The left-only forms `LCmd`,
`LOption`, `LCtrl` and `LShift` match only the left key, and the right-hand
forms `RCmd`, `ROption`, `RCtrl` and `RShift` match only the right one. A
combo names at most one form of each role, so `Cmd-RCmd-A` is a config
error. The left-only forms are for matching input only: a modmap target
names `Cmd` or `RCmd`, never `LCmd`. Which key gets which role depends on
the keyboard type:

| Type | Cmd | Option | Ctrl |
|---|---|---|---|
| `apple` | Left/Right Meta | Left/Right Alt | Left/Right Ctrl |
| `windows` | Left/Right Alt | Left/Right Meta | Left/Right Ctrl |
| `ibm` | Left Alt | Left Ctrl | CapsLock |
| `chromebook` | Left Alt | Left Ctrl | (see defaults spec) |

Toshy reaches the same result with a trick: it modmaps Cmd onto Right Ctrl
as a "virtual Cmd" so its keymaps can tell Cmd apart from Ctrl. cabbie tracks
roles directly instead, so the trick isn't needed. The outputs match
Toshy's exactly.

**PC keyboards map by label.** The `windows` type maps by *position*:
Toshy puts Cmd on Alt, because Alt sits next to the space bar where a Mac's
Cmd is. cabbie defaults the other way. A PC keyboard, including a laptop's
built-in one, is treated as `apple`: the Windows key is Cmd and Alt is
Option. So Win-Tab switches apps and Win-C copies, the same as Cmd on an
external Apple keyboard. Every keyboard on the machine then follows one
rule, so switching between the laptop and an external Apple keyboard
changes nothing. The `pc_layout` setting picks between the two:

- `label` (default): PC keyboards resolve to `apple`.
- `position`: PC keyboards resolve to `windows`, which is Toshy's behavior.

A per-device entry in `devices.override` beats this setting.

- When `multi_lang` is off (the default), the right-hand roles act like the
  left-hand ones, except that Right Option emits Right Alt rather than Left
  Alt, as in Toshy. On a layout with a level-3 shift it is AltGr. When
  `multi_lang` is on, Right Option stays Right Alt (AltGr, for level-3
  characters) and Right Cmd stays its own role. Right Alt is then Right
  Option on every keyboard type. Right Option and Right Cmd match only
  `ROption` and `RCmd` rows, never `Option` or `Cmd` rows.
- Within one keymap, a sided row beats an either-side row: with Left Cmd
  held, `LCmd-A` wins over `Cmd-A`. Across keymaps, the first keymap with a
  matching row still wins.
- Each role has a **default output** for each context, matching Toshy's
  modmaps:

  | Role | `gui` | `terminal` |
  |---|---|---|
  | Cmd | Ctrl | Ctrl |
  | Option | Alt | Alt |
  | Ctrl | Super | Ctrl |
  | Shift | Shift | Shift |
  | Fn | none | none |

  In GUI apps physical Ctrl becomes Super, as in Toshy. That puts GNOME's
  Super shortcuts on the key where a Mac has Control, and the shipped
  keymaps map physical Ctrl combos (Ctrl-Tab, emacs-style Ctrl-A/E) to
  their Linux equivalents. In terminals Ctrl stays Ctrl, so ^C and ^R work.
- The Cmd and Ctrl roles' default output is always the left-hand key,
  whichever side was pressed: Cmd and Right Cmd go out as Left Ctrl, and
  the right Ctrl key in a GUI app goes out as Left Super. Right Option and
  Right Shift keep their side. The Fn role has no default
  output: Fn on its own sends nothing, though a keymap may still emit the
  `FN` key. Both points differ from Toshy (keys-defaults.md, divergences 10
  and 11).
- A combo with no keymap entry goes out through these defaults: Cmd-R with
  nothing mapped arrives as Ctrl-R.
- Context `remote` (remote desktop and VM clients) turns roles off entirely.
  Physical keys pass through unchanged, so the remote machine can do its own
  mapping.

### Pipeline

Every input event passes through these stages in order:

1. **Device filter.** The event comes from a grabbed device, or cabbie never
   sees it.
2. **Modmaps.** Plain modmaps turn one key into another (for example, the
   numpad keys into digits). Multipurpose modmaps give a key a tap identity
   and a hold identity (for example, CapsLock taps as Esc and holds as Cmd).
   For each input key, the first matching modmap wins.
3. **Roles.** Modifier keys become roles, according to the device's type.
4. **Keymaps.** When a non-modifier key is pressed, cabbie searches the
   ordered keymap list. The first keymap whose `when` matches *and* that has
   an entry for the current (roles + key) combo decides the action. With no
   entry anywhere, the combo goes out through the role defaults.
5. **Output.** Actions are emitted on the uinput device, with throttle
   pacing (see Output).

### Modifier suspend

A role key's press is held back, not emitted, until cabbie knows what it is
for. The press is released when one of these happens:

- A non-modifier key is pressed. The keymap result decides what gets
  emitted, so a remapped combo never leaks its input modifier.
- Pointer activity occurs (see Pointer awareness).
- The suspend timeout expires. The modifier is then emitted through its
  default output.
- The modifier is released alone. A tap is emitted as press then release,
  which keeps tap-sensitive features working (for example the tap-is-Super
  settings, and GNOME's locate-pointer on a Ctrl tap).

Why this exists: if Alt reaches Firefox or VSCode and is then released with
no key in between, the app focuses its menu bar. A remap such as
Option-Left → Ctrl-Left produces exactly that sequence (Alt down, Alt up,
Ctrl-Left) unless the Alt is held back.

The suspend timeout is global, with per-app overrides. The global default is
0 ms, which means instant modifier response for games and drawing apps.
Shipped overrides set 1 s for the Firefox and VSCode groups, matching Toshy.

### Pointer awareness

Cmd-click has to arrive as Ctrl-click, which means the modifier must already
be emitted when the click lands.

- cabbie watches pointer devices (mice and touchpads) without grabbing them.
- Any pointer activity resumes suspended modifiers at once. That includes
  motion, wheel, touch contact and button presses.
- cabbie also records when the pointer was last active. If a modifier goes
  down within the recency window (default 500 ms) after pointer activity, it
  is emitted at once instead of being suspended. This rescues a click with
  no motion before it, which would otherwise land before the modifier.
- What remains unrescuable is a motionless click on a mouse that has seen no
  activity in the window. That is the floor of a design that doesn't grab
  the pointer, and it matches Toshy.

### Bound output (Cmd-Tab)

An action marked `bind` keeps its output modifiers held for as long as the
input role stays held.

Cmd-Tab → Alt-Tab must hold Alt down while Cmd is held, so that repeated
Tab presses step through the switcher and releasing Cmd picks the app.
Without `bind`, the switcher opens and closes on every press. The same
applies to Cmd-`, to tab navigation, and to workspace switching.

### Key repeat

On Wayland the compositor generates key repeat from held keys, and libinput
ignores the kernel's repeat events (value 2).

- For an action that is a single chord, cabbie holds the output key down
  while the input key is held, and drops input repeat events. The compositor
  then repeats the output, so emacs-style Ctrl-F held down keeps moving
  right.
- Sequences, macros and text actions fire once per press and never repeat.
- If modifiers change during a repeat, the held output is released and the
  new combo is evaluated as a fresh press.

### Output

- Passthrough events (no remap) are written immediately with no added delay.
- Synthetic actions are paced, chords and sequences alike. Every synthetic
  key event gets at least 1 ms before and 1 ms after it. On top of that, a
  configurable `throttle` (`pre_ms`, `post_ms`, each 0–150 ms) applies to
  every synthetic event.
- The defaults are 8 ms pre and 12 ms post, the values Toshy's installer
  set on Brandon's machines.
- Pacing exists because zero-gap synthetic events get reordered or dropped
  by IBus and by some Wayland clients. This is a known source of stuck keys.
- cabbie tracks every output key it has pressed. Disabling, a focus change
  mid-chord, device removal, SIGTERM, SIGINT and panic all release them.

### Devices

- At startup and on hotplug, cabbie classifies every `/dev/input/event*`
  device as keyboard, pointer, virtual or ignored.
- A keyboard reports `EV_KEY` with letter keys and `KEY_ENTER`. Pointers
  (`EV_REL` or touch axes) are watched but never grabbed.
- A virtual device has bus type `BUS_VIRTUAL` or a sysfs path under
  `/devices/virtual/input/`, which is where uinput devices (RustDesk,
  ydotool, cabbie's own outputs) live. Virtual devices are not grabbed unless
  an include rule names them. cabbie's own output devices are never grabbed,
  whatever the rules say.
- Devices that BlueZ creates through uhid (`/devices/virtual/misc/uhid/`)
  report their real bus, usually Bluetooth, and are classified like any
  other device. BLE keyboards always come up this way, and so do classic
  Bluetooth keyboards when BlueZ's `UserspaceHID` is on (its default).
- Include and exclude rules can match on:
  - device name,
  - `/dev/input/by-id` path,
  - a synthetic ID `b<bus>:v<vendor>:p<product>:e<version>:n<name-hash>`,
    optionally followed by `@<phys>`,
  - the device's uniq value.

  `/dev/input/eventN` paths are accepted but discouraged, because they change
  across boots. Exclude wins over include.
- Some USB receivers present a keyboard and a pointer as a single device.
  When such a device is grabbed, its non-key events (`EV_REL`, `BTN_*`) are
  forwarded unchanged on a separate cabbie pointer device.
- Keyboard type is resolved per device, in this order:
  1. a forced override in settings (`kbtype_override`),
  2. a per-device entry in `devices.override`,
  3. the shipped name patterns (Apple, IBM and Chromebook lists),
  4. a type word appearing in the device name,
  5. otherwise it is a PC keyboard: `apple` when `pc_layout = "label"` (the
     default), or `windows` when `pc_layout = "position"`.

  The result is cached per device. This mirrors Toshy's `getKBtype`, except
  for the step-5 default. Under `label`, laptop keyboards such as
  `AT Translated Set 2 keyboard` resolve to `apple` with no per-device
  config, and so does the Keychron K3. Under `position` the K3 would
  resolve to `windows`, so the shipped settings type it as `apple` in
  `devices.override` (keys-defaults.md, Device entries); under `label` that
  entry changes nothing.
- A keyboard is grabbed only when nothing on it is down. If a key or button
  is down when cabbie would grab it (at start, on hotplug, on a retry, on
  `SetEnabled(true)` or after a reload), cabbie reads it without a grab and
  acts on none of its events, which reach the desktop as usual, and grabs it
  at the first `SYN_REPORT` after which nothing on it is down. Until then it
  is not part of the engine's view. A key that never comes up leaves the
  keyboard ungrabbed; this is logged once. Grabbing with a key down would
  strand that key on the desktop, which never sees its release.
- If a grab fails with EBUSY, cabbie logs one line and doesn't retry that
  device until it is replugged.
- A keypad exclusion list removes devices (for example a Razer Naga) from
  the numpad modmaps.

### Focus and context

- Focus is the tuple (app_id, wm_class, title). A focus source pushes it
  through `SetFocus` whenever the focused window changes or its title
  changes.
- Title matters. Thunderbird compose windows, preferences dialogs that
  Cmd-W should close, Dolphin dialogs and the XDG Open/Save dialogs are all
  told apart by title.
- When the overview is shown or the session locks, the extension pushes
  `("org.gnome.Shell", "gnome-shell", "")`. Without this, Toshy's bug
  returns: the terminal keymap stays active in the overview search field, so
  Cmd-A fails there.
- App matching is by pattern. A `when` app pattern is an anchored,
  case-insensitive regular expression, tested against both wm_class and
  app_id.
- Groups (`groups.toml`) come in two kinds, each in its own section. A
  name is defined in one section only. A `when` clause refers to a group as
  `@name`.
  - An **app group** (`[app]`), such as `terminals`, `remotes` or
    `browsers_firefox`, is a list of rules. A rule is an app pattern, an
    `@app_group`, or a table `{ app, not_app, title, not_title }` whose
    given fields must all hold, so a group can match a dialog by app and
    title together. The group matches if any rule matches.
  - A **title group** (`[title]`), such as `thunderbird_compose_titles`, is
    a list of title patterns and `@title_group`s.
  - An app group is used only under `app` and `not_app`, and a title group
    only under `title` and `not_title`. Anything else is a config error.
  - Groups may refer to groups of the same kind. A cycle is a config error.
- The context is `remote` if the app matches `@remotes`, otherwise
  `terminal` if it matches `@terminals`, otherwise `gui`.
- The desktop comes from `XDG_CURRENT_DESKTOP`, falling back to
  `XDG_SESSION_DESKTOP` and then `DESKTOP_SESSION`. The distro comes from
  `/etc/os-release`. Keymaps can be gated on them.

### Screen focus (KVM)

When keyboard-sharing software has handed the keyboard to another machine,
cabbie must stop remapping. Toshy does this by watching the sharing
software's log, and cabbie ports that behavior.

- A watcher thread covers Deskflow, Synergy, Input Leap and Barrier. It
  finds the running process by scanning `/proc`, not by calling `pgrep`.
  Deskflow 1.24+ runs as a single `deskflow-core` binary, which is told
  apart by its `server` and `client` arguments.
- The watcher only runs when this machine is the **server**, meaning the
  machine whose keyboard is shared. It detects that from the process
  arguments or from a `started server` line in the log. On a client, screen
  focus stays on.
- The log comes from each product's known paths. These are Toshy's lists,
  for example `~/.local/state/Deskflow/deskflow.log` and
  `~/.config/Synergy/synergy.log`. When several candidates exist, cabbie
  picks the one with the most recent timestamped entry, ignoring logs whose
  newest entry is more than 8 hours old.
- cabbie follows the log with inotify and handles rotation and truncation.
  A line containing `leaving screen` turns screen focus off, and
  `entering screen` turns it back on. Deskflow 1.27 writes
  `leaving computer` and `entering computer` instead, and those count the
  same. Matching is case-insensitive.
- While screen focus is off, every modmap and keymap is bypassed and input
  passes through untouched, because the sharing software is reading the raw
  keys. Held output keys are released at the transition.
- If the watcher fails (no readable log, or a parse error), screen focus is
  assumed on, with one log line. A broken watcher must never leave the
  keyboard unmapped.
- `SetScreenFocus` lets other sharing tools drive the same state. The
  watcher and D-Bus calls both write the latest state; the most recent
  write wins.

### Keymaps and modmaps

Shipped files are installed to `/usr/share/escapefromny/keys/`, and the user
tree lives at `~/.config/escapefromny/keys/`.

- The lists are assembled from `keymaps/*.toml` and `modmaps/*.toml` in
  filename order. Each file holds one or more `[[keymap]]`, `[[modmap]]` or
  `[[multipurpose]]` tables, which keep their order within the file.
- A user file with the same name as a shipped file replaces it. A user file
  with a new name slots in by name, so `05-mine.toml` is evaluated before
  everything shipped.
- A `when` clause is the AND of any of these keys. An omitted key matches
  everything.
  - `app`, `not_app`: an app pattern, an `@app_group`, a rule table, or a
    list of these.
  - `title`, `not_title`: title patterns and `@title_group`s.
  - `device`, `not_device`: device name patterns.
  - `kbtype`: one or more of `apple`, `windows`, `ibm`, `chromebook`.
  - `context`: one or more of `gui`, `terminal`, `remote`.
  - `desktop`, `distro`, `desktop_version`.
  - `feature`: a feature flag that must be on.
  - `setting`: a table of settings and the values they must have, for
    example `{ capslock_mode = "esc_and_cmd" }`.
  - `numlock`, `capslock`: LED state.
  - `state`: a table of state variables and their values (see State).

  In `setting` and `state`, a value may be a list, which matches any listed
  value, as `kbtype` and `context` lists do:
  `{ capslock_mode = ["esc_and_lctrl", "esc_and_lctrl_role_swap"] }`. An
  empty list is a config error, and every element must have the kind of
  the setting or variable.
- A modmap can make a modifier key **raw** with the target
  `{ raw = "LEFTCTRL" }`, in a `[[modmap]]` map or as a multipurpose
  `hold`. Only the eight modifier keys can be raw. A raw key gets no role.
  It goes out as itself as soon as it is pressed, modifier suspend never
  holds it back, and it never matches a role row: with a raw Left Ctrl
  held, neither `Cmd-G` nor `Ctrl-G` fires, and an unmapped G goes out as
  Ctrl-G. `capslock_mode = "esc_and_lctrl"` uses this to hold a plain Linux
  Ctrl in GUI apps.
- The left-hand tokens `RawCtrl`, `RawAlt`, `RawShift` and `RawSuper` match
  a held raw key of that kind, on either side. Like roles, they match
  exactly: no row without `RawCtrl` fires while a raw Ctrl is held. They
  combine with roles, as in `Ctrl-RawCtrl-G`. In the `remote` context
  every modifier key is raw, so only rows written with raw tokens or with
  no modifiers match there.
- In a multipurpose entry, `tap` is always a literal key and `hold` is a
  key or a role. `tap = "Cmd"` is a config error, and `tap = "Fn"` is the
  `FN` key, while `hold = "Fn"` is the Fn role.
- Remapping is suppressed everywhere when the screen doesn't have input
  focus (see Screen focus), which covers the `screen_has_focus` condition
  every Toshy keymap carries.

### Actions

The right-hand side of a keymap entry is one of these:

| Form | Meaning |
|---|---|
| `"Ctrl-Shift-T"` | Emit a chord. Output modifiers are `Ctrl`, `Alt`, `Shift`, `Super`, `AltGr`. |
| `[a, b, …]` | Sequence. Each element is any action. |
| `{ bind = "Alt-Tab" }` | Chord whose output modifiers stay held while the input role is held. |
| `{ sleep_ms = 200 }` | Pause inside a sequence (0–2000). |
| `{ text = "about:preferences" }` | Type a string as US-layout keystrokes. |
| `{ unicode = "€" }` | Type characters through IBus (Ctrl-Shift-U, hex, Space). |
| `"ignore"` | Swallow the combo. |
| `"pass"` | Emit the input through the role defaults, stopping lower keymaps from matching. |
| `{ set = "name", value = … }` | Set a state variable. |
| `{ latch = "name", on = a, off = b, then = "toggle" \| "keep" }` | Branch on a boolean state. |
| `{ multitap = [a1, a2, …] }` | Act by tap count within `tap_interval`. |
| `"launcher"` | The configured launcher (`Shift-Ctrl-Space` by default, bound to the GNOME overview). |
| `{ exec = ["cmd", "arg"] }` | Spawn detached as the user, with no shell. |
| `{ builtin = "…" }` | Run a built-in command (see below). |
| `{ notify = "…" }` | Show a desktop notification through `org.freedesktop.Notifications`. The text must not be blank. |

The built-in commands are `toggle_enabled`, `toggle_forced_numpad`,
`toggle_capslock_notify`, `toggle_numlock_notify`, `diagnostics`,
`type_context` and `log_context`. `type_context` types the report that
`diagnostics` shows as keystrokes. `log_context` writes the same report to
the log as one line and emits nothing.

Modmap targets are key names, role names or raw keys (see Keymaps and
modmaps), so CapsLock can hold as `Cmd`. A multipurpose entry has the form
`{ tap = KEY, hold = KEY_OR_ROLE }` and
resolves on release or when the multipurpose timeout expires (default 1 s).

### State

Some Toshy behaviors need memory between key presses. cabbie supports named
state variables, declared in `settings.toml`.

- A variable is either a boolean or a string, and has a default.
- `reset = "app_change"` puts the variable back to its default whenever the
  focused wm_class changes.
- `reset = "next_key"` makes it one-shot: it is cleared after the next key
  press that doesn't set it again.
- An action can read a variable's value, written as `"$name"`. This is what
  makes dead keys work.

The shipped defaults use state for two things:

- **Enter-to-rename.** In file managers, Enter sends F2 (rename) until a
  find, location or new-folder action flips it to Enter. The variable resets
  when the app changes.
- **Dead keys.** On the Option-character layouts, the accent is typed and
  selected, then the next key types the composed character over it. Escape
  keys leave the accent in place.

### Features and settings

`settings.toml` holds all of the following. Each is toggled at runtime
through D-Bus and from the menu of the extension's "Mac keys" Quick
Settings tile, and persists to `~/.local/state/cabbie/runtime.toml`,
never to the config tree.

- **Feature flags**, matching Toshy's overlays: `macos_globals`,
  `terminal_ergo`, `finder_mods`, `enter_to_rename`, `browser_shortcuts`,
  `vscode_shortcuts`, `dialog_ergo` and `level3_left_alt`, plus user flags
  `user_a` through `user_f`. All default to on.
- **Settings**, with Toshy's defaults:

  | Setting | Values | Default |
  |---|---|---|
  | `capslock_mode` | `caps`, `caps_and_cmd`, `cmd`, `esc_and_cmd`, `esc_and_lctrl`, `esc_and_lctrl_role_swap`, `lctrl_role_swap` | `caps` |
  | `option_chars` | `off`, `us`, `abc` | `us` |
  | `forced_numpad` | bool | true |
  | `altgr_on_menu_key` | bool | true |
  | `media_arrows_fix` | bool | false |
  | `multi_lang` | bool | false |
  | `enter_is_cmd` | bool | false |
  | `l_cmd_tap_is_super` | bool | false |
  | `l_opt_tap_is_super` | bool | false |
  | `sublime_in_vscode` | bool | false |
  | `kbtype_override` | `auto` or a type | `auto` |
  | `pc_layout` | `label`, `position` | `label` |

- **Timeouts:** `suspend`, `multipurpose`, `tap_interval` (0.15–1.5 s),
  `min_tap_delay` (0.05–0.5 s) and `pointer_recency`. Each has a global value
  and can be overridden per app with a `when`. The first matching override
  wins, separately for each timeout.
- **`throttle`:** `pre_ms` (default 8) and `post_ms` (default 12).
- **`launcher`:** a chord or `{ exec = [...] }`. The default is
  `Shift-Ctrl-Space`, which the install binds to GNOME's `toggle-overview`.
- **`screen_focus`:** `watch = true` (the default) enables the KVM watcher
  (see Screen focus).
- **Devices:** `devices.include`, `devices.exclude`, `devices.override`
  (type per device) and `devices.keypad_exclude`.
- **Notifications:** capslock and numlock state changes, forced-numpad
  toggles, and config errors are reported through
  `org.freedesktop.Notifications`.

### Lifecycle

- `SetEnabled(false)` releases every grab and every held output key.
  `SetEnabled(true)` grabs again.
- Config files are watched. A valid change applies from the next key press.
  An invalid change keeps the last good config and sends one notification
  naming the file, line and reason.
- Emergency release: holding Left Ctrl + Left Alt + Escape for 2 s calls
  `SetEnabled(false)`, and config cannot remap it. F16 does the same thing,
  as in Toshy, for keyboards that have that key.
- Diagnostics dump: F15 writes a diagnostics dump to the log. Like F16, it
  is a fixed key in the daemon, not config.
- Diagnostics: double-tapping Shift-Option-Cmd-I sends a notification with
  the window class, title, device, keyboard type, context, matched groups and
  the keymaps that are active. A single tap passes through as
  Shift-Alt-Ctrl-I. `cabbie context` prints the same information.

## Interfaces

### Binary

`cabbie` is a single binary built on `std::thread` and channels, with no
async runtime in the hot path. Subcommands:

- `cabbie serve`: runs the daemon.
- `cabbie devices`: lists every input device with its classification, type,
  synthetic ID and the reason it was classified that way.
- `cabbie check [path]`: validates the whole config tree, or one file, and
  exits non-zero on error.
- `cabbie test --app <class> [options] <combo>...`: plays one or more
  combos in order, in the context described, and prints what each would
  emit and which keymap or modmap decided it. The options set the title,
  keyboard type, app id, device, desktop, distro, desktop version,
  settings, features, state variables, LED state and tap count. A combo is
  written in Mac terms (`Shift-Cmd-N`) or as physical keys
  (`keys:CAPSLOCK+C`). It needs no devices and no running daemon.
- `cabbie context`: prints the live context from the running daemon.
- `cabbie doctor`: checks the installation (see Permissions and install).

### D-Bus (session bus)

The well-known name is `com.escapefromny.cabbie`, the object is
`/com/escapefromny/cabbie`, and the interface is `com.escapefromny.cabbie1`.

- `SetFocus(app_id: s, wm_class: s, title: s)`
- `SetScreenFocus(has_focus: b)`, for sharing tools the built-in watcher
  doesn't cover (see Screen focus).
- `SetEnabled(enabled: b)`
- `SetFeature(name: s, on: b)`
- `SetSetting(name: s, value: v)`
- `Status() -> a{sv}`: enabled state, context, active keymaps, devices,
  feature flags, settings, and the config error if there is one.
- Signal `StatusChanged()`.

No key events cross this interface in either direction.

zbus is used through its blocking API on its default async-io executor.

### GNOME extension

- The extension calls `SetFocus` on `notify::focus-window`, and on
  `notify::title` of the focused window, debounced to 50 ms. It passes
  `NO_AUTO_START`.
- When the overview is shown or the screen locks, it pushes the
  gnome-shell focus tuple.
- EscapeFromNY ships as one package: menu bar, borders and cabbie. The
  extension's preferences turn each part on or off. Turning "Mac keys" off
  calls `SetEnabled(false)` and stops pushing focus. The choice persists
  across logins, and the extension re-applies it whenever the daemon
  restarts, which it detects from `NameOwnerChanged` on
  `com.escapefromny.cabbie`.
- A "Mac keys" Quick Settings tile (a `QuickMenuToggle`) holds the enable
  toggle; its menu has the feature flags, `capslock_mode` and
  `option_chars`. This replaces Toshy's tray. It is not in the App menu,
  which is about the focused app (menu-sources plan, B1-5). A toggle
  keybinding is a setting, unbound by default.

### Config example

```toml
# keymaps/40-browsers.toml
[[keymap]]
name = "Firefox Browsers Overrides"
when = { app = "@browsers_firefox", feature = "browser_shortcuts" }
[keymap.map]
"Cmd-Comma"       = ["Ctrl-T", { sleep_ms = 200 }, { text = "about:preferences" }, { sleep_ms = 200 }, "Enter"]
"Shift-Cmd-N"     = "Shift-Ctrl-P"
"Cmd-Backspace"   = ["Shift-Home", "Backspace"]   # Gecko ignores Ctrl-Shift-Backspace
"Shift-Cmd-Minus" = "ignore"
```

The left-hand side of an entry uses roles (`Cmd`, `Option`, `Ctrl`,
`Shift`, `Fn`, and the `L` and `R` variants) and raw tokens (`RawCtrl` and
friends), plus an evdev key name without `KEY_`.
The right-hand side uses output modifiers. An unknown name anywhere is a
config error.

### Permissions and install

The install sets up the following. Everything specific to cabbie is
cabbie's to install, update and remove: the EscapeFromNY package calls
cabbie's install and owns none of these files. Each item except the shipped
tree was learned the hard way by Toshy.

- The shipped tree, `/usr/share/escapefromny/keys/` (Keymaps and modmaps).
  Install replaces the whole tree with the release's `defaults/`, so a file
  dropped from a release does not linger; uninstall removes it. The user
  tree under `~/.config` is never touched.
- A udev rule: `SUBSYSTEM=="input", GROUP="input", MODE="0660",
  TAG+="uaccess"`, and the same for `KERNEL=="uinput"`.
- `/etc/modules-load.d/uinput.conf`, so the uinput module loads at boot.
- A libinput quirk that marks cabbie's virtual keyboard as
  `AttrKeyboardIntegration=internal`. Without it, libinput never pairs the
  virtual keyboard with the touchpad, and disable-while-typing (palm
  rejection) silently stops working on laptops.
- `cabbie.service`, a systemd user unit with
  `WantedBy=graphical-session.target`, `Restart=on-failure` and
  `TimeoutStopSec=5`, so a stop that hangs can't hold the keyboards for
  systemd's default 90 s.
- Two GNOME settings, the same ones Toshy applies:
  - `org.gnome.mutter overlay-key` is set to `''`. Physical Ctrl is Super
    in GUI apps, so otherwise every lone Ctrl tap would open the overview.
  - `org.gnome.shell.keybindings toggle-overview` is set to
    `['<Shift><Control>space']`, the launcher's default target.

`cabbie doctor` verifies all of these, plus the following:

- The user is in the `input` group.
- No XKB option that reassigns modifiers is set, such as `altwin:*`,
  `ctrl:*` or `caps:*`. Any of these silently breaks Cmd-C and friends.
- Toshy is not running.
- The EscapeFromNY extension is enabled.
- When `option_chars` is not `off`, IBus is the active input method
  framework and its Unicode entry (Ctrl-Shift-U) works. `doctor` checks this
  by asking the user to type a test character, or with `--non-interactive`
  by checking that `ibus-daemon` is running and the GNOME input-method
  setting points at IBus.

Cutover from Toshy (not part of cabbie itself, but part of acceptance):

1. Stop and disable both Toshy units.
2. Remove Toshy's udev rule and libinput quirk, and install cabbie's. The
   GNOME settings are already what cabbie wants.

## Errors and edge cases

- **Missing permission on /dev/input or /dev/uinput.** `serve` exits
  non-zero with a message naming the missing group or rule. It doesn't loop.
- **No keyboards found.** cabbie keeps running, waits for hotplug, and
  reports zero devices.
- **A device is unplugged mid-chord.** Every output key held on its behalf
  is released.
- **Two keyboards are in use.** Roles are tracked per device and the output
  is merged, so Cmd held on one keyboard plus C pressed on the other is
  Cmd-C.
- **No focus source.** This happens when the extension is off or on another
  desktop. Context is `gui` with an empty app, so only keymaps without an
  `app` condition match.
- **Terminal copy with nothing selected.** In Ptyxis and Konsole,
  Ctrl-Shift-C with no selection falls through to the shell as SIGINT and
  kills the running process. The shipped default sends Ctrl-Insert for Cmd-C
  in those terminals. The cost is stray escape-sequence noise at the prompt,
  which is far better than a dead process.
- **IBus is not running.** `unicode` actions are skipped, with one log line
  and one notification per session. The Option key then falls through to
  Alt plus the key.
- **App without IBus support.** A few toolkits ignore IBus's Unicode entry
  and show the raw hex digits instead (some Electron builds started without
  IBus, and some X11-only apps). This is a known limitation, as it is in
  Toshy. A per-app keymap can set `option_chars`-style entries to `pass`
  for such an app.
- **Option characters in terminals.** They are disabled in terminals and
  remotes, as in Toshy, so Option keeps working as Meta there
  (Option-B and Option-F move by word in the shell).
- **Trace logging.** Combos and key codes are never logged unless
  `RUST_LOG=cabbie=trace` is set. Trace mode prints a warning at startup that
  it records keystrokes.

## Constraints

- Passthrough events add less than 1 ms at p99. The hot path does not
  allocate. Synthetic output is bounded by the throttle settings.
- All app regexes are compiled once when the config loads. Context matching
  is evaluated once per focus change, not once per key.
- Single static binary. Dependencies: `evdev`, blocking `zbus`, `serde`,
  `toml`, `regex`, `notify`. No Tokio.
- Source files stay under about 300 lines.
- cabbie lives in its own repo, `escapefromny/cabbie`, beside `daemon` and
  `extension`, and shares no code with the menu daemon. It ships as part of
  the EscapeFromNY package, which installs it by calling cabbie's own
  install (Permissions and install).

## Out of scope

- Focus sources other than the GNOME extension. The D-Bus interface is the
  extension point for KDE, wlroots and COSMIC. Keymaps gated on those
  desktops are still ported as data.
- RustDesk-specific handling, in either direction. For now its uinput
  keyboard follows the general rule for virtual devices (not grabbed), and
  its client window is not in `@remotes`. Revisit once it has been used
  with cabbie.
- Toshy's tray, GTK preferences app and SQLite preferences store.
- Keycode correction for non-US layouts (Toshy's
  `keyboard_layout_correction`, off by default there).
- Apple Touch Bar device quirks.
- A GUI config editor.
- Migrating a user's own Toshy customizations.
- Moving the menu and border configs from JSON to TOML.

## Test plan

cabbie is Linux-only, and its tests run on Linux. Unit tests never open a
real input device. The engine, device classification, output pacing and
pointer handling all run against trait-backed fakes and recorded fixtures.

Device integration tests run only with `CABBIE_DEVICE_TESTS=1`, and only on
a host that has the `cabbie-test*` libinput-ignore udev rule.

- They create every device they use through uinput: source keyboards,
  pointers and combo receivers, all named `cabbie-test*`. cabbie grabs
  them, and the test reads cabbie's output back.
- In test mode cabbie's output devices are also named `cabbie-test*`, so
  the desktop never sees them.
- cabbie refuses to grab anything else in test mode.

Behavior that needs a real desktop is verified by hand during acceptance
on buildserver: focus, the overview, Cmd-click, and typing into real apps.

- **Parity.** The committed parity test is the inventory test suite from the
  defaults spec. It is written entirely in cabbie's own words.
- **Local parity check.** `tools/toshy-parity` is a script that is
  committed, but never its output. On a machine with Toshy installed, it
  execs the user's Toshy config with stubbed context and evaluates the same
  contexts against Toshy and `cabbie test`. It then prints the contexts and
  Mac shortcuts where the two differ.
  - The script contains no Toshy code or data. It reads them from the
    install at run time.
  - Intentional divergences are filtered out by category.
  - Whoever reads the gap report updates the inventory. The defaults are
    then fixed from the inventory, never from the report.
- **Engine table tests.** These cover:
  - roles for each keyboard type,
  - modifier suspend: a lone tap, a remapped combo leaking no modifier, and
    resume on timeout,
  - `bind` held across repeated Tab presses,
  - repeat for chords, and no repeat for sequences,
  - multipurpose tap and hold,
  - latch semantics for Enter-to-rename,
  - one-shot dead-key state,
  - multitap counts,
  - throttle pacing.
- **Stuck-key property test.** Random input streams are mixed with random
  focus changes, suspends, binds and device removal. Once every input key is
  released, every output key must be released.
- **Pointer.** With a simulated pointer device, Cmd-click arrives as
  Ctrl-click, both with motion before the click and with motion inside the
  recency window.
- **Devices.** Fixtures cover a physical keyboard, the Keychron in both
  modes, a combo receiver, RustDesk's uinput device, ydotool, cabbie's own
  devices, a mouse and a power button. Type resolution order is tested too.
- **Config.** Tests cover:
  - parsing, and error locations,
  - filename ordering, and user files replacing shipped ones,
  - group references,
  - per-app timeout overrides,
  - keeping the last good config after an invalid reload.
- **D-Bus.** Every method is tested against an in-process bus.
- **Screen focus.** Fixture logs for each of the four products cover:
  - leaving and entering lines toggling screen focus,
  - a client-role process leaving screen focus on,
  - stale logs ignored and the most recent log chosen,
  - log rotation and truncation followed,
  - a watcher failure falling back to focused.
- **Manual acceptance on buildserver.** Cut over from Toshy (see Permissions
  and install), then:
  - Exercise each default keymap group in Firefox, Chrome, Ptyxis (including
    Cmd-C with no selection while `sleep 100` runs), VS Code, Nautilus
    (Enter-to-rename) and an XDG Save dialog.
  - Cmd-Tab: cycle through the switcher with Cmd held down.
  - On the laptop's built-in keyboard, with no per-device config, Win-Tab
    switches apps, Win-C and Win-V copy and paste, and Alt-Left moves by
    word. These must behave exactly like Cmd and Option on the external
    Apple keyboard.
  - Cmd-Space opens the overview, and a lone Ctrl tap does not.
  - Cmd-click a link.
  - Open the overview and type Cmd-A in its search field.
  - Lock the screen.
  - Reboot and confirm the journal is quiet.

## Open questions

None.
