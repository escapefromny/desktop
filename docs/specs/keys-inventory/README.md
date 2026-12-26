# Keyboard behavior inventory

This directory is step 1 of the clean-room process in
[keys-defaults.md](../keys-defaults.md): a description, in cabbie's terms, of
everything Toshy config `20260726` does on a keyboard. It is written to be
implemented and tested without Toshy. The M9 defaults are written from it,
and every table row becomes a `cabbie test` case.

## Files

| File | Covers |
|---|---|
| [roles.md](roles.md) | Which physical key gets which role, per keyboard type, context and `multi_lang` |
| [modmaps.md](modmaps.md) | Numpad, media-key arrows, CapsLock modes, tap-and-hold keys, AltGr on Menu |
| [settings.md](settings.md) | Timeouts, pacing, keypad exclusion, keyboard-type detection, desktop and distro values, special keys |
| [enter-to-rename.md](enter-to-rename.md) | The `enter_rename` state variable |
| [deadkeys.md](deadkeys.md) | The `deadkey` state variable and how the dead-key tables work |
| [groups.md](groups.md) | Every group: its apps and identifiers |
| `deadkeys-*.md` | Dead-key tables (ABC Extended in four parts, U.S., ending a dead key) |
| `option-chars-*.md` | Option and Shift-Option characters |
| [level3.md](level3.md) | Left Option reaching the AltGr layers |
| [apps.md](apps.md), `filemanagers*.md`, [browsers.md](browsers.md) | Per-app rules |
| [jetbrains.md](jetbrains.md), [vscode.md](vscode.md), [sublime.md](sublime.md), [editors.md](editors.md) | Editors and IDEs |
| [dialogs.md](dialogs.md) | Preference-window Cmd-W and tab-key fixes |
| `terminals*.md` | Terminals |
| `desktops-*.md`, [every-app.md](every-app.md) | Desktop window-manager keys and the rules every app gets |
| [diagnostics.md](diagnostics.md) | Tap-count diagnostics |
| [lessons.md](lessons.md) | Each lesson from keys-defaults.md, the rows that carry it, and its test name |
| [gaps.md](gaps.md) | Behavior cabbie's vocabulary cannot yet express, and spec discrepancies |

## Sections

Every table sits in a section with this header:

```
### <title>

Section: `<id>` · Slot: `<file>` · position <n>

Context: `<when>`

Test: `<test context>` or `[<test context>, ...]`
```

- **Section** is a stable id. Tests are named `<id>/<Mac shortcut>`.
- **Slot** is the shipped file the rule belongs in (keys-defaults.md,
  Ordering), and **position** is its place among the sections in that file.
  Precedence is slot order, then position: the first section whose Context
  matches and that has a row for the combo decides. Sections are listed in
  precedence order within each inventory file too.
- **Context** is a cabbie `when` clause as a TOML inline table, using only
  keys.md's `when` keys. `app` patterns are anchored, case-insensitive
  regular expressions (`a|b` is one pattern with alternatives). `@name` is a
  group from [groups.md](groups.md); a group can also be used for `title`
  and `not_title` (gaps.md G9).
- **Test** is the context a test sets up before pressing the row's Mac
  shortcut. It holds `app` (used as both wm_class and app_id), `title`,
  `kbtype`, `desktop`, `distro`, `desktop_version`, `setting`, `state`, and
  `features_off` (features to turn off; every other feature stays on).
  Unset keys take the default test environment below. A list means one test
  per element; "test 2" in a row note is the second element.

When one source rule applies in GUI apps and terminals but some of its rows
use the Ctrl role (which is physical Ctrl only in GUI apps), those rows form
a companion section, marked "(GUI apps only)", directly after it.

## Columns

Every table has the same four columns:

`| Mac shortcut | Linux output | Effect | Why |`

- **Mac shortcut**: input roles and one key, joined by `-`, roles in the
  order `Fn`, `Ctrl`, `Shift`, `LOption`, `ROption`, `Option`, `RCmd`,
  `Cmd`. Roles are keys.md's (`Cmd`, `Option`, `Ctrl`, `Shift`, `Fn` and the
  right-hand `RCmd`, `ROption`, `RCtrl`, `RShift`). `Option` matches either
  Option key; `ROption` matches only the right one; `LOption` matches only
  the left one (not in keys.md yet, gaps.md G1). The key is the evdev name
  without `KEY_`, in CamelCase as keys.md writes it (`LeftBrace`, `PageUp`,
  `Grave`, `Kp1`, `Print`).
- **Linux output**: the action, in the notation below.
- **Effect**: what the user gets.
- **Why**: the reason, when it isn't obvious, plus row notes: where the row
  is shadowed under one of the tests, and which gap it depends on.

In [roles.md](roles.md) and [modmaps.md](modmaps.md) the first column holds
a physical key instead of a combo, and the second holds the modmap target.

## Output notation

Output chords use Linux modifiers `Ctrl`, `Alt`, `Shift`, `Super`, `AltGr`,
in that order, and an evdev key name. A bare key name (`LeftMeta`, `Esc`) is
that key tapped alone. Each form maps to one keys.md action:

| Inventory | keys.md action |
|---|---|
| `Ctrl-Shift-T` | `"Ctrl-Shift-T"` |
| `[a, b, …]` | `[a, b, …]` |
| `bind(Alt-Tab)` | `{ bind = "Alt-Tab" }` |
| `sleep(200)` | `{ sleep_ms = 200 }` |
| `text("about:preferences")` | `{ text = "about:preferences" }` |
| `unicode(U+00E9)` (several code points: typed in order) | `{ unicode = "é" }` |
| `unicode($deadkey)` | `{ unicode = "$deadkey" }` |
| `ignore` | `"ignore"` |
| `set(enter_rename=true)` | `{ set = "enter_rename", value = true }` |
| `set(deadkey="U+00B4")`, `set(deadkey="")` | `{ set = "deadkey", value = "U+00B4" }`, `value = ""` |
| `latch(enter_rename, on=A, off=B, then=toggle)` | `{ latch = "enter_rename", on = A, off = B, then = "toggle" }` |
| `multitap(a, b, …)` | `{ multitap = [a, b, …] }` |
| `launcher` | `"launcher"` |
| `builtin(toggle_forced_numpad)`, `builtin(diagnostics)` | `{ builtin = "…" }` |

Forms with no keys.md action yet, each listed in gaps.md:
`notify(font_hint)` (G6), `text(<context report>)` (G7), `log(<line>)` (G8).

Modmap targets: `key(PageUp)` is a plain key; `role(Cmd)` is a role;
`raw(LeftCtrl)` is a key that keeps no role (G3);
`multipurpose(tap=X, hold=Y)` is a tap-and-hold key, where `X` and `Y` are
keys or roles.

A row whose output equals the role default (for example `Cmd-C` → `Ctrl-C`)
is still listed when the source lists it: it stops a later section from
taking the combo, so it ports as the same chord (or `"pass"`).

## Default test environment

Keyboard type `apple`, `pc_layout = "label"`, no desktop, distro or
desktop_version, every feature on, `deadkey = ""`, `enter_rename = true`,
NumLock off, and every setting at keys.md's default except
`option_chars = "off"`. Option characters are switched off in tests so that
Option rows in app sections are reachable; their own sections turn them on.
Because `level3_left_alt` is on, some Option-letter rows are only reachable
with it off; their sections say so with `features_off`.

## Probe key

Modmap and role rows give a target, not a combo. Their tests hold the key
and press `F5`, because no keymap row matches F5 alone or with one modifier
in any of their test contexts (only `editors.sublime` has F5 rows). The
output is then the target's own: a role gives its default chord
(`role(Cmd)` + F5 → `Ctrl-F5`; `role(Ctrl)` + F5 → `Super-F5` in GUI apps,
`Ctrl-F5` in terminals), and a raw key gives that Linux key plus F5. A
letter would reach keymap rows instead (`Ctrl-A` is Home in GUI apps, and
`level3.left-option` takes left Option with a letter).

## Ordering

Slots, in precedence order: `modmaps/10-hardware.toml`,
`modmaps/20-multipurpose.toml`, `modmaps/30-capslock.toml`,
`modmaps/40-roles.toml`, `keymaps/10-deadkeys.toml`,
`keymaps/15-option-chars.toml`, `keymaps/20-user-hardware.toml`,
`keymaps/30-apps.toml`, `keymaps/35-filemanagers.toml`,
`keymaps/40-browsers.toml`, `keymaps/45-editors.toml`,
`keymaps/50-dialogs.toml`, `keymaps/60-terminals.toml`,
`keymaps/70-gui-overrides.toml`, `keymaps/90-general-gui.toml`,
`keymaps/99-diagnostics.toml`. `keymaps/20-user-hardware.toml` holds an
empty placeholder rule for keys on the user's own hardware, then the
level-3 section. The source refreshes its context with a modmap that runs on
every key (`modmaps/00-context.toml`); it is dropped, because cabbie
computes the context once per focus change.

Desktop rules (70) come after terminal rules (60) but apply in terminals as
well, except where a row uses the Ctrl role. So in a terminal the terminal
sections win for combos they share; the rows note this as "shadowed under
test 2".

## Divergences

These are keys-defaults.md's eleven intentional divergences, the only places
the inventory departs from the source. The ids are stable and do not follow
that list's numbering, which is given with each.

- **D1** PC keyboards map by label (divergence 1).
  Sections gated on `kbtype = "windows"` still port; their tests need
  `pc_layout = "position"` or a forced `windows` type.
- **D2** Virtual devices are not grabbed by default (divergence 2).
- **D3** Deprecated and commented-out source rules are not listed
  (divergence 3).
- **D4** `option_chars` defaults to `"us"` in cabbie (divergence 4).
- **D5** Enter-to-rename also resets on app change (keys.md, State); the
  source resets it on the next key press in another app (divergence 7). See
  [enter-to-rename.md](enter-to-rename.md).
- **D6** The diagnostics macro texts are cabbie's own wording
  (divergence 8).
- **D7** Diagnostics applies in GUI apps and terminals only, not in the
  `remote` context (divergence 5; gaps.md G10).
- **D8** `multi_lang` follows keys.md, Roles: the source's right-key
  behavior with it on is not ported (divergence 6; gaps.md G11).
- **D9** The Remmina main window is not a remote client: `@remotes`
  excludes it by title (divergence 9; gaps.md S1, [groups.md](groups.md)).
- **D10** Role default outputs use the left-hand key (keys.md, Roles); the
  source emits the right-hand Ctrl for the Cmd role and the right-hand Super
  for the right Ctrl key (divergence 10).
- **D11** The Fn role has no output; the source passes the Fn key through
  (divergence 11).

## Counts

Against keys-defaults.md's summary:

| Spec | Inventory | Reconciliation |
|---|---|---|
| 198 keymaps and modmaps | 198 source rules, plus one generated at runtime (level 3) | The spec count omits the level-3 rule, which exists only at runtime. |
| 1,461 combo entries | 1,459, plus 94 level-3 rows | The spec's figure includes two examples inside documentation strings, which are not rules. |
| 489 dead-key combos | 537 per-accent rows, plus 25 + 118 rows that end or replace a pending accent | 489 counts the ABC Extended tables only; the U.S. tables add 48. |
| 188 Option-character combos | 188 (94 per layout) | matches |
| 92 modmap entries | 92, of which the 9 in the dropped context-refresh modmap are identity entries | matches |

The keymap tables hold 1,554 rows: the 1,459 source entries, with the
NumLock entry written as two rows (its output depends on `forced_numpad`),
plus the 94 level-3 rows. [roles.md](roles.md) and [modmaps.md](modmaps.md)
hold the 83 live modmap entries.
