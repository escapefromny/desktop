# Config vocabulary extensions

keys-defaults.md (Errors and edge cases) says behavior the config
vocabulary cannot express is handled by extending the vocabulary. This file
records each extension cabbie-config makes beyond keys.md, citing the gap in
the behavior inventory (`escapefromny/docs/specs/keys-inventory/gaps.md`).

## G1. Left-only input roles

keys.md's input roles are `Cmd`, `Option`, `Ctrl`, `Shift`, `Fn` and the
right-hand `RCmd`, `ROption`, `RCtrl`, `RShift`. cabbie-config adds the
left-hand `LCmd`, `LOption`, `LCtrl` and `LShift`.

- `Cmd` matches either Cmd key, `LCmd` only the left one, `RCmd` only the
  right one; likewise for Option, Ctrl and Shift.
- A keymap combo names at most one form of each role: `Cmd-RCmd-A`,
  `LOption-Option-A` and `LShift-RShift-A` are errors ("`LCmd` and `RCmd`
  are both Cmd; a combo names one of Cmd, LCmd or RCmd"), located at the
  second form.
- The left-only forms are input roles only. A modmap target names the role
  a key takes on (`Cmd`, `RCmd`, …); `LCmd` there is an error.
- In code: `Role::LCmd` and friends, `Role::base()` (the either-side form)
  and `Role::side()` (`Side::Either | Left | Right`). How the engine
  resolves a held left key against `Cmd` and `LCmd` rows is M2's (and G2's)
  business; the config only records which form a row names.

## G3. Raw modifier keys

`modmaps.esc-and-lctrl` holds a plain Linux Ctrl, one that sends Ctrl
rather than the Ctrl role's Super. cabbie-config adds a modmap target for
that, and left-side tokens that match it.

- **Target.** `{ raw = "LEFTCTRL" }`, in a `[[modmap]]` map or as a
  `[[multipurpose]]` `hold`. The key must be one of the eight modifier keys
  (`LEFTCTRL`, `RIGHTCTRL`, `LEFTALT`, `RIGHTALT`, `LEFTSHIFT`,
  `RIGHTSHIFT`, `LEFTMETA`, `RIGHTMETA`); anything else is an error ("`raw`
  keeps a modifier key out of the role system, and `B` is not a modifier
  key; map it to `"B"` instead"). A `tap` is always a key (G4), never raw.
- **What it does.** A raw key gets no role. It is emitted as itself as
  soon as it goes down, it is never held back by modifier suspend, and it
  never matches a role row: with a raw Left Ctrl held, `Cmd-G` and
  `Ctrl-G` rows do not fire, and an unmapped G goes out as Ctrl-G.
- **Left-side tokens.** `RawCtrl`, `RawAlt`, `RawShift` and `RawSuper`
  name a held raw key of that kind, either side of the pair. Like roles,
  they must match exactly: `RawCtrl-G` fires only when the raw keys held
  are exactly one or both Ctrl keys, and no row without `RawCtrl` fires
  while a raw Ctrl is held. They combine with roles (`Ctrl-RawCtrl-G`).
  `RawAltGr` is not a token (`RawAlt` covers Right Alt).
- **"Also matches a Ctrl with no role".** There is no hidden rule that
  makes Cmd rows fire for a raw Ctrl. An inventory row carrying that note
  is written twice in the same keymap: once as written, and once with
  `Cmd` replaced by `RawCtrl` (`"Cmd-G" = "F3"` and `"RawCtrl-G" = "F3"`;
  `"Ctrl-Cmd-G"` and `"Ctrl-RawCtrl-G"`). Both rows sit in one keymap, so
  they have the same precedence.
- **Terminals.** The inventory's esc-and-lctrl hold is "a plain Ctrl in GUI
  apps, the Ctrl role in terminals". That is two `[[multipurpose]]`
  tables, one with `when.context = "gui"` and `hold = { raw = "LEFTCTRL" }`,
  one with `context = "terminal"` and `hold = "Ctrl"`, not a special case
  in the engine.
- **Remote clients** turn roles off (keys.md, Roles), so there every
  modifier key is raw and only rows written with `Raw…` tokens or with no
  modifiers can match.
- In code: `ModTarget::Raw(Key)` (`ModTarget::RAW_KEYS` lists the allowed
  keys), and `InputCombo::raw`, a `Mods` set that never holds `AltGr`.

## G4. A multipurpose tap is a literal key

In `[[multipurpose]]` maps, `tap` is always a key name; `hold` is a key name
or a role. `tap = "Cmd"` is an error ("`Cmd` is a role; `tap` must be a
key"). Because `tap` takes only keys, `tap = "Fn"` is the `FN` key, while
`hold = "Fn"` is the Fn role.

## G5. A list of values in a `state` condition

`state = { deadkey = ["´", "¨"] }` matches when the variable has any listed
value, as `kbtype` and `context` lists do. A single value still works. An
empty list is an error ("empty list for `deadkey` matches nothing"), and
every element must have the variable's kind.

## G6. The `notify` action

`{ notify = "…" }` shows a desktop notification through
`org.freedesktop.Notifications`. It is allowed wherever a chord is: as a
whole entry, inside a sequence, and as a latch branch or multitap element,
so Shift-Option-K can be
`[{ unicode = "\uF8FF" }, { notify = "This character needs a font with the Apple logo" }]`.
The text must not be empty or blank, and may hold newlines but no other
control characters. The engine never shows it itself: it emits a notify
effect that the daemon carries out.

## G7 and G8. Context builtins

Two builtins join keys.md's five:

- `type_context` types the context report that `diagnostics` shows (window
  class, title, device, keyboard type, context, matched groups and active
  keymaps) as keystrokes, for the second tap of Shift-Option-Cmd-T.
- `log_context` writes the same report to the log as one line and emits
  nothing, for the third tap of Shift-Option-Cmd-H.

## G9. App groups and title groups

`groups.toml` has two sections:

```toml
[app]
terminals = ["kitty", ".*ptyxis.*"]
dialogs_escape = [
    { app = ".*nautilus", title = ".*properties|preferences" },
    { app = "zenity|qarma" },
]
remotes = ["anydesk", { app = "org.remmina.Remmina", not_title = "Remmina Remote Desktop Client" }]

[title]
thunderbird_compose_titles = ["Write:.*", "Compose:.*"]
```

- An **app group** is a list of rules. A rule is a bare app pattern string
  (tested against wm_class and app_id), an `@app_group`, or a table
  `{ app, not_app, title, not_title }` whose given fields must all hold.
  The table's `app`/`not_app` take app patterns or app groups, and its
  `title`/`not_title` take title patterns or title groups; a rule table
  cannot nest another rule table. The group matches if any rule matches.
- A **title group** is a list of title patterns and `@title_group`s.
- In a `when` clause, `app`/`not_app` take app patterns, app groups and
  rule tables; `title`/`not_title` take title patterns and title groups;
  `device`/`not_device` take patterns only.
- Using an app group under `title` (or a title group under `app`) is an
  error at the reference: "`@x` is an app group; use it with app or
  not_app". A name is defined in one section only.
- Groups may refer to groups of the same kind, in any order; cycles are
  errors. Each group is compiled once and shared by every reference.

## G13. A list of values in a `setting` condition

`setting = { capslock_mode = ["esc_and_lctrl", "esc_and_lctrl_role_swap"] }`
matches when the setting has any listed value. Errors are as for G5.

## A `bind` at the end of a sequence

deadkeys-escape.md (`deadkeys.escape`) has rows that type the pending
accent, then bind, then clear the accent:
`[unicode($deadkey), bind(Alt-Tab), set(deadkey="")]`. keys.md lets a
sequence element be any action but gives no meaning to a bind in the
middle of one, so cabbie-config allows a `bind` in a sequence only as the
last thing the sequence emits:

```toml
"Cmd-Tab" = [{ unicode = "$deadkey" }, { bind = "Alt-Tab" }, { set = "deadkey", value = "" }]
```

- **Rule.** Once a sequence element can start a bind (a `bind`, a nested
  sequence holding one, or a latch with one in a branch), every later
  element of that sequence must be a `set`. Anything else is an error at
  that element: "only `set` can follow a `bind` in a sequence: the bind
  keeps its modifiers down until the role is released, so it goes last".
  The rule applies to every sequence, including one nested in another, a
  latch branch or a multitap element.
- **What it does.** The elements run in order, as in any sequence. The
  bind taps its chord and keeps its output modifiers down for as long as
  any input role held when it fired, other than Shift, stays held,
  exactly as a whole-entry bind does (keys.md, Bound output: releasing
  Cmd picks the app, and Shift only steps backwards); Shift holds it only
  when no other role is held, and with no role held it is a plain
  chord. The `set` actions after it then apply.
- **Repeat.** A sequence fires once per press (keys.md, Key repeat), so
  holding the key does not hold or repeat the bound chord's key. Pressing
  it again runs whichever row matches then: in the dead-key rows the accent
  is cleared, so the next Tab is the ordinary `{ bind = "Alt-Tab" }` and
  Alt stays down.
- **Tightened.** Before this, a latch with a bind in a branch could sit
  anywhere in a sequence. It now follows the same rule.

## Other alignments with the inventory

These are not gaps in gaps.md, but the inventory writes them this way, so
the config accepts them:

- **State `type`.** `[state.NAME]` may say `type = "bool"` or
  `type = "string"` (README.md and enter-to-rename.md do). It is optional,
  since `default` already fixes the kind, and must agree with `default`.
- **`desktop_version` lists are any-of.** desktops-gnome.md writes
  `desktop_version = ["3", "40", "41", "42", "43", "44"]` to mean any of
  those versions, so a list is any-of like every other `when` list. One
  string may hold several comparisons that must all hold: `">=40, <45"`.
  See `crates/cabbie-config/src/version.rs` for the grammar.
- **Timeout defaults.** settings.md gives the keymapper defaults the parity
  baseline relies on: `tap_interval` 250 ms and `min_tap_delay` 70 ms.

## Decided elsewhere

- **G2** (which key a right-hand role emits) is engine behavior, not
  config: see `crates/cabbie-core` (`roles` module) and the M2 report.
  Right Option emits Right Alt; every other right-hand role emits what its
  left-hand form does.
- **G10** (diagnostics in remote clients) and **G11** (the `multi_lang`
  quirks) are intentional divergences: diagnostics is GUI and terminal
  only, and `multi_lang` follows keys.md as written.
- **G12** (the F15 diagnostics-dump key) is a fixed key, like F16, and
  needs no config vocabulary. Both are intercepted in the engine
  (`crates/cabbie-core`, `engine/fixed.rs`) on the physical key, before
  modmaps, so no modmap or keymap can remap them: F15 emits
  `Effect::DiagnosticsDump`, and F16 (or Left Ctrl + Left Alt + Escape held
  for 2 s) releases every output key and emits `Effect::EmergencyDisable`.
- **Pointer activity and `[[multipurpose]]` keys.** keys.md says a
  multipurpose key "resolves on release or when the multipurpose timeout
  expires", and that Cmd-click has to arrive as Ctrl-click. cabbie
  resolves an undecided multipurpose key whose hold is a modifier (a role,
  a raw key or a modifier key) as its hold on a pointer **button press or
  wheel step**, from a watched pointer or forwarded from a combo receiver,
  before the click goes out, so CapsLock-click (CapsLock held as Cmd) is a
  Ctrl-click and CapsLock-scroll zooms. Motion does not decide the key: it
  only resumes held roles and records the time for the recency window, so
  a CapsLock tap made while the mouse moves still types Esc. Only physical
  buttons count as a button press (mouse, misc, joystick and gamepad
  buttons, and stylus buttons). Touch contact (`BTN_TOUCH` and every
  `BTN_TOOL_*`: a finger, a multi-finger tap, a pen, an eraser or a palm
  landing) and touch movement are motion, so a CapsLock tap made while a
  finger lands on the touchpad still types Esc. The cost: tap-to-click is
  synthesized by libinput, so cabbie sees only the touch, and a
  CapsLock-held tap-to-click is a Ctrl-click only once CapsLock has been
  held past `multipurpose_ms`; a physical click (a clickpad press
  included) is a Ctrl-click at once. The recency window never decides a
  multipurpose key.
- **`numlock` and `capslock` while a lock is unknown.** keys.md makes
  them LED state, and cabbie reads that from the keyboards it grabs. A
  lock is unknown until a keyboard that has its LED opens: an Apple
  keyboard has no Num Lock LED, and a keyboard with no LEDs says nothing
  about either. While a lock is unknown, a `when` part naming it holds for
  neither value (so a keypad key goes out as it is and the desktop, which
  knows its own state, decides what it types), a press of that lock key
  changes nothing in cabbie (no notification, no LED write), and the lock
  is taken from the next keyboard with its LED. cabbie never reads the
  desktop's lock state.
