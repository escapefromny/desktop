# Gaps

keys-defaults.md (Errors and edge cases) says behavior that cabbie's
vocabulary can't express blocks parity, and the vocabulary is extended
rather than the behavior dropped. These are the places where the inventory
needs something keys.md does not have yet (G), and where the specs and the
source disagree (S). Each names the rows that depend on it.

## Vocabulary

**G1. Left-only Option.** Rows that must match only the left Option key:
the 94 rows of `level3.left-option`, and `gui.kbtype-cbk-ibm`
`LOption-Backspace`. keys.md has `ROption` but no left-hand role. Needed:
`LOption` (and, for symmetry, `LCmd`, `LCtrl`, `LShift`) as input roles
that match only the left key, while `Option` keeps matching either.

**G2. Which physical key a right-hand role emits.** The source emits Right
Alt for right Option even with `multi_lang` off, so on a layout with a
level-3 shift there it is AltGr. The AltGr-on-Menu hold does the same.
keys.md says that with `multi_lang` off the right-hand roles act like the
left ones. Needed: a rule for what `ROption` emits by default (Right Alt or
Left Alt), and a precedence rule for side-specific rows versus either-side
rows (the inventory assumes a right-only row beats an either-side row only
when it comes first, as everywhere else).

**G3. A Ctrl with no role.** `modmaps.esc-and-lctrl` holds a plain Linux
Ctrl in GUI apps, which sends Ctrl rather than the Ctrl role's Super. In the
source, rows written for Cmd without a side also fire for that plain Ctrl;
those rows carry the note "Also matches a Ctrl with no role" (40 rows).
Needed: a `raw(KEY)` modmap target that keeps a key out of the role
system, and a decision on whether Cmd rows should match it. The simplest
port gives raw keys no role and lets them pass through.

**G4. Tap a literal key from a tap-and-hold key.** The tap-is-Super
settings tap Left Meta itself, not the Ctrl role. keys.md's multipurpose
form is `{ tap = KEY, hold = KEY_OR_ROLE }`, which allows this if `KEY` is
always a literal key; that needs saying.

**G5. A list of values in a `state` condition.** `deadkeys.escape` and
`deadkeys.abc.rearm` mean "any accent pending" and list every value. Either
`state` accepts a list (as `kbtype` and `context` do), or a "non-empty"
test is added.

**G6. Notification action.** Shift-Option-K in `optchars.us` types the
private-use Apple logo and shows a notification that it needs a font that
has the glyph. keys.md has no notification action. Options: a
`{ notify = "…" }` action, or drop the notification (the character is still
typed) as a recorded divergence.

**G7. Text built from the current context.** The second tap of
Shift-Option-Cmd-T (`diagnostics.multitap`) types a report of the current
window and device. Needed: a built-in that types what `diagnostics` shows,
for example `{ builtin = "type_context" }`.

**G8. Log-only action.** The third tap of Shift-Option-Cmd-H writes one
line to the log and emits nothing.

**G9. Title rules inside groups, and title groups.** `dialogs_escape`,
`dialogs_closewin`, `file_open_save_dialogs`, `dolphin_enter_is_enter`,
`jdownloader` and `remotes` (S1) need rules that combine an app pattern with `title` or
`not_title`; `thunderbird_compose_titles` is a group of title patterns used
under `title` and `not_title`. keys.md's groups are app pattern lists.

**G10. Diagnostics in remote clients.** The source's diagnostics rule is
active in remote clients too, where roles are off. There the physical keys
it sees are the plain modifier keys, so it fires on Shift, Alt, Right Ctrl
and I on an Apple keyboard. With roles off, cabbie has no way to write that
row. Needed: a decision. Either diagnostics stays reachable in remotes
through raw keys, or it is GUI and terminal only (a divergence).

**G11. `multi_lang` on.** With it on, the source leaves some right-hand keys
unmapped, and its rules read them through their key identity: a right Super
acts as the Ctrl role in GUI apps, and Right Ctrl acts as Cmd everywhere
(roles.md). keys.md says Right Option stays AltGr and Right Cmd "stays its
own role", which does not describe either quirk. Needed: a decision on
whether to port the quirks (via `raw(…)` and G3) or define cleaner
behavior as a divergence.

**G12. Diagnostics dump key.** F15 writes a diagnostics dump to the log.
keys.md defines F16 (emergency release) but not F15.

**G13. A list of values in a `setting` condition.** `modmaps.lctrl-to-caps`
applies under two CapsLock modes.

## Spec discrepancies

**S1. Remmina main window.** keys-defaults.md says the Remmina main window
is excluded from `remotes` by title. In the source the live remote check
uses app patterns only, so the main window counts as a remote client too.
The title exclusion appears only in an older structure no rule uses.
Decision: follow the spec. [groups.md](groups.md) gives both Remmina rules
`not_title = "remmina remote desktop client"`, the title Remmina's main
window reports (its full application name). Only the main window is
excluded; every other Remmina window, a connection included, stays remote.
Test: in `org.remmina.remmina` (and in `remmina`) titled `Remmina Remote
Desktop Client`, the context is `gui` and Cmd-C → `Ctrl-C`; titled with a
connection name, the context is `remote` and roles are off.
Resolved: keys-defaults.md lists the departure as divergence 9 (README.md,
D9).

**S2. Unused feature flags.** `enter_to_rename` and the six user flags are
declared in the source, but no rule tests them. Parity: cabbie declares
them and no rule tests them either, so turning one off changes nothing
([enter-to-rename.md](enter-to-rename.md), `enter-to-rename/flag-off`).

**S3. Option-Tab in terminals.** The spec's lesson says Option-Tab is
ignored in GUI apps. The source rule also applies in terminals.

**S4. Enter-to-rename reset.** keys.md resets the variable on app change;
the source resets it on the next key press in another app (README.md, D5).

**S5. Counts.** keys-defaults.md's summary counts are reconciled in
README.md, Counts.

**S6. Desktop sources.** keys.md says the desktop comes from
`XDG_CURRENT_DESKTOP`. The source falls back to `XDG_SESSION_DESKTOP` and
`DESKTOP_SESSION`, and overrides the result when a Wayfire socket exists
(settings.md).

**S7. SpaceFM menu pacing.** keys-defaults.md's lesson lists SpaceFM with
Krusader and PCManFM-Qt as file managers whose menu macros need pauses.
The source's SpaceFM rule has no pause in any row. Its one menu macro,
`fm.spacefm` `Cmd-Comma` → `[Alt-V, P]`, is sent without a pause and
only opens the View menu, because SpaceFM ignores keys while a menu is
open; Cmd-F does nothing for the same reason. Parity is the rows as
written, without pauses. Adding a pause would be a behavior change, and it
is not known to make the macro work. Resolved: keys-defaults.md's lesson
now names Krusader, PCManFM-Qt and Vivaldi, and says SpaceFM's macro ships
without pauses.

**S8. Keychron K3 under `pc_layout = "position"`.** keys.md says the
Keychron K3 needs no per-device entry, which holds under the default
`"label"`, where it resolves to `apple` at step 5. The source ships an
entry that makes it `apple` whatever the layout. With no entry, cabbie
resolves it to `windows` under `"position"`, where parity would give
`apple`. Resolved: the shipped settings carry a `devices.override` entry
typing `Keychron Keychron K3` as `apple` (keys-defaults.md, Device entries;
keys.md, Devices), so it is `apple` under both layouts
([settings.md](settings.md), Keyboard type).
