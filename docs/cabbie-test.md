# `cabbie test`

`cabbie test` prints what one or more combos would do in a context you
describe, and which keymap or modmap decided it. It loads the same config
tree as the daemon (the shipped tree, then
`~/.config/escapefromny/keys`). It needs no devices and no running daemon.
Every run uses a fresh engine on a frozen clock, so the same arguments
always print the same report.

The clock only moves between `--taps` taps, by the `min_tap_delay` in
effect, so every tap counts; nothing ever times out. A combo in Mac terms
holds its roles as suspended roles, so it shows what the keymaps decide.
A `keys:` step goes through the whole pipeline instead, modifier suspend
included: with a suspend timeout of 0 ms (the global default) a role key
goes out at once, so a remap after it shows that modifier's lone tap
first (`LEFTCTRL`, `HOME` for `keys:LEFTMETA+LEFT` with `Cmd-Left` mapped
to `Home`). F15 and F16 are fixed keys (`diagnostics_dump`,
`emergency_disable`) and never reach the keymaps.

The report format below is stable: the first line names its version, and
any change to the format changes that number. The inventory tests (M9)
read it.

## Command line

```
cabbie test --app <class> [--title <t>] [--kbtype <k>] [options] <combo>...
```

| Flag | Value | Default |
|---|---|---|
| `--app` (required) | the window's wm_class | — |
| `--app-id` | the window's app_id | the `--app` value |
| `--title` | the window title | empty |
| `--kbtype` | `apple`, `windows`, `ibm`, `chromebook`, or `pc` (resolved by `pc_layout`) | `apple` |
| `--device` | the keyboard name `when.device` tests | `cabbie-test keyboard` |
| `--desktop` | a desktop name, normalized as the daemon does (`ubuntu:GNOME` → `gnome`) | none |
| `--distro` | an os-release ID, normalized (`Ubuntu` → `ubuntu`) | none |
| `--desktop-version` | the desktop's major version, a whole number | none |
| `--setting` | `name=value`, as in `settings.toml`; repeatable | the config's value |
| `--feature` | `name=on` or `name=off`; repeatable | the config's value |
| `--state` | `name=value` for a declared state variable (`true`/`false`, or a string), set once the window is focused, so a `reset = "app_change"` variable keeps it; repeatable | its default |
| `--numlock`, `--capslock` | `on` or `off` | `off` |
| `--taps` | tap each step's last key this many times (1–100), for multitap | `1` |

Flags and combos may come in any order. Each flag except the repeatable
ones may be given once. Combos are played in order, as steps, on one
engine, so state set by one step is seen by the next (a dead key, then the
key it composes with).

A combo is either:

- **Mac terms**, as written on the left side of a keymap entry:
  `Shift-Cmd-N`, `ROption-E`, `RawCtrl-G`. Its roles and raw keys are held
  as such, whatever physical keys would make them, and its key is tapped
  as if the modmaps had produced it. In a remote context roles have no
  output, so use raw tokens or physical keys there.
- **Physical keys**, `keys:` then kernel key names joined by `+`:
  `keys:CAPSLOCK+C`, `keys:RIGHTALT+E`. They go through the whole
  pipeline: modmaps, the keyboard type's role table, then keymaps. All but
  the last are pressed in order, the last is tapped, and the rest are
  released in reverse.

After each step, anything still pending (a multitap, a tap-and-hold key)
is resolved as if its time had come.

### Exit status

| Status | Meaning |
|---|---|
| 0 | the report was printed |
| 1 | the config tree failed to load; its errors are printed as by `cabbie check` |
| 2 | a usage error, a flag value the engine does not know, or a `--state` entry the config does not declare; one line on stderr starting `cabbie test: ` (or `cabbie: ` with the usage text, for a malformed command line) |

## Report format

```
cabbie-test 1
context: terminal
kbtype: apple
step: Cmd-C
  keymap: keymaps/20-terminals.toml:1:1 "Terminals": "Cmd-C" = "Ctrl-Shift-C"
  output: Ctrl-Shift-C
  events: +LEFTCTRL*, +LEFTSHIFT*, +C*, -C*, -LEFTCTRL*, -LEFTSHIFT*
step: keys:CAPSLOCK
  modmap: modmaps/10-caps.toml:1:1 "Caps": CAPSLOCK -> ESC
  defaults: ESC
  output: ESC
  events: +ESC, -ESC
state: deadkey = ""
```

Lines, in order:

1. `cabbie-test 1`: the format version.
2. `context: <gui|terminal|remote>`: the focused app's context.
3. `kbtype: <type>`: the keyboard type after `kbtype_override` and
   `pc_layout`.
4. For each step, `step: <combo>`, with the combo in canonical form (roles
   in the order `Cmd Option Ctrl Shift Fn`, then the left forms, then the
   right forms; then raw tokens in the order `RawCtrl RawAlt RawShift
   RawSuper`; then the key's kernel name: `Cmd-Shift-N`, `Cmd-UP`). Then,
   indented by two spaces, one line per decision, in the order they were
   made:
   - `modmap: <origin> "<name>": <KEY> -> <target>`: a modmap or
     tap-and-hold key changed a key. The target is a key name, `role
     <Role>`, or `raw <KEY>`.
   - `keymap: <origin> "<name>": "<combo>" = <action>`: a keymap entry
     fired. The action is written in config syntax, canonically, so it can
     be pasted back into a keymap.
   - `multitap: <origin> "<name>": "<combo>" taps <n> = <action>`: a
     multitap entry fired the action for `n` taps.
   - `defaults: <combo>`: no keymap had an entry, so the combo went out
     through the role defaults.

   `<origin>` is `path:line:column` of the table that holds the entry, as
   in `cabbie check` errors.
5. Then, for each step:
   - `output: <token>, …` or `output: none`. A token is:
     - a chord, `Ctrl-Shift-T`, for each non-modifier key press, with the
       modifiers down at that moment. Output modifiers are written in the
       order `Ctrl Alt Shift Super AltGr`, and keys by kernel name.
     - a modifier key name (`LEFTCTRL`) when it was pressed and released
       with no key in between: a lone tap.
     - `repeat(<KEY>)` for a key repeat.
     - `sleep(<ms>)`, `exec([…])`, `notify("…")`, `builtin(<name>)`,
       `diagnostics_dump` (F15) and `emergency_disable` (F16) for pauses
       and effects, in order with the keys.
   - `events: <event>, …` or `events: none`: every key event written to
     the output device. `+KEY` is a press, `-KEY` a release, `=KEY` a
     repeat; a trailing `*` marks a synthetic event (paced by the
     throttle), and no `*` a passthrough one.
   - `stuck: <KEY>, …`, only when an output key is still down after
     every key of the step is up. This is a bug in cabbie; please report
     it.
6. `state: <name> = <value>` for every declared state variable after the
   last step, sorted by name. Booleans are `true`/`false`; strings are
   quoted and escaped as Rust string literals are (`\"`, `\\`, `\n`, and
   `\u{…}` for characters that do not print).

Lines never contain tabs. Fields are separated by `: ` and lists by `, `.

## As a library

The same run is available to Rust code through `cabbie_core::probe`:

```rust
use std::sync::Arc;
use cabbie_core::probe::{Scenario, run};

let config = Arc::new(cabbie_config::load(&roots)?);
let mut s = Scenario::new("firefox");
s.steps.push(Scenario::step("Cmd-W")?);
let report = run(&config, &s)?;
assert_eq!(report.steps[0].output, ["Ctrl-W"]);
print!("{report}"); // the format above
```

`Scenario`'s parsers (`step`, `keyboard`, `setting`, `feature`,
`state_entry`, `switch`) are the ones the command line uses, with the same
error messages.
