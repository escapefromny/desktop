# Inventory test generator

Turns the behavior inventory (escapefromny `docs/specs/keys-inventory/`)
into cabbie's committed inventory tests (keys-defaults.md, Test plan). The
generated files live in `crates/cabbie/tests/inventory/`, and
`crates/cabbie/tests/inventory.rs` plays every case against the shipped tree
(`keys/` of the configs repo, `$EFNY_CONFIGS_DIR` else `../configs`)
through `cabbie_core::probe`, the engine behind `cabbie test`. The Rust
side needs only the committed files and the configs repo, so `just check`
runs it without an inventory checkout.

## Regenerating

Run this on any machine with Python 3.11 or later and an escapefromny
checkout, from the cabbie root:

```
python3 -I tools/inventory-tests/generate.py \
    /Users/tester/work/escapefromny/escapefromny/docs/specs/keys-inventory
```

It replaces every `*.cases` file, the `MANIFEST`, the `structure/` tree
(see Structure) and `groups.rules` (see Groups) in
`crates/cabbie/tests/inventory/`. A second argument writes them somewhere
else instead. It leaves `cases.rs`, `alternatives.rs` and
`expected-failures.txt` alone. The same inventory always gives the same
output, so after an inventory change
the diff of the generated files shows exactly which expectations moved.
Regenerate whenever the inventory changes, then run `just check`.

The generator fails loudly rather than guessing. It stops on any of these:

- a malformed section or row: inside a section, every line starting with
  `|` must be the table's header (the line above the `|---` separator), the
  separator, or a well-formed row;
- a duplicate section id or slot position;
- a group whose rule count differs from the count groups.md states;
- a shadow note that names no row;
- a group sample that misses its own rule;
- an override that names no case or section, or a keymap-case override
  without its `action`;
- a structure override that no longer matches its section (see Structure).

Its own tests need no inventory:

```
python3 -I -B -m unittest discover -s tools/inventory-tests
```

## What becomes a case

- **Keymap rows.** Each row becomes one case per test context in its
  section's `Test` line.
  - The case types the row's Mac combo and expects the row's Linux output,
    as `cabbie test` reports it. The modifier-state rules are those of
    `expect.py`, which follows `cabbie_core::format::output`.
  - When the row has a "Shadowed under test N by `X`" note, that test
    expects X's row instead. A one-sided combo (`LOption-…`) falls back to
    X's side-less form.
  - The case also names the action of the entry that must decide it
    (`action`), written the way the report's `keymap:` line writes it
    (`show.py`, after cabbie-config's `Action::show`). The runner compares
    it with the step's last `keymap:` or `multitap:` line, so a `bind`
    turned into a plain chord (same tokens), a lost `set`, or another
    keymap deciding fails the case. A multitap case names the action of
    its tap. `[set(v=true), bind(X)]` is written as the latch the shipped
    tree uses for it, because a sequence never repeats (keys.md, Key
    repeat): `{ latch = v, on = bind X, off = { latch = v, on = bind X,
    off = bind X, then = "toggle" }, then = "keep" }`.
  - A row that also matches a Ctrl with no role (gaps.md G3) gets a
    `/raw-ctrl` twin, typed with `RawCtrl` in place of `Cmd`.
  - A multitap row gets one case per tap count (`/taps-n`). The tap that
    types the context report is left out, because its text depends on the
    run.
  - Every state variable the row's action writes is checked afterwards
    (`state_after`), as is any other variable that changed. Cases start
    from `enter_rename = true` and `deadkey = ""` plus the Test's `state`.
  - A boolean the action writes with the value it would start with is
    preset to the opposite (`state enter_rename=false` for a row that sets
    it true), so its `state_after` line fails on its own when the write is
    lost. `cabbie test --state` applies the state after the initial focus,
    so the preset survives the focus. Expected output is played from the
    preset start (a latch's output depends on it). No preset is made for a
    variable the Test sets, for one whose opposite start would take a
    branch that no longer writes it, or for `deadkey`, which selects
    keymaps, so another start value would test another row.
- **Modmap and role rows** (modmaps.md, roles.md) are typed as physical
  keys.
  - A key target types `keys:KEY`.
  - A role or raw target types `keys:KEY+F5` and expects the role's
    default output modifier with F5.
  - A multipurpose row types a tap (`/tap`), and a hold past the
    multipurpose timeout with F5 (`/hold`).
  - F5 is the probe key because no keymap row binds it bare or with a
    single modifier. Letters such as C or A would hit keymap rows and test
    those rows instead of the modmap.
- **Groups** (groups.md). Each rule of each app group becomes one case.
  - The case focuses a window built from the rule: the first `|`
    alternative of each pattern, with `.*` written as `x`.
  - It expects the sorted list of every app group the window is in. That
    list is worked out from groups.md's own rules, so the case checks the
    shipped `groups.toml` against the inventory, not against itself.
  - A rule's `not_app` and `not_title` fields each get one more case
    (`/not-app`, `/not-title`): the rule's window with the app, or the
    title, sampled from the exclusion instead. Its expected groups are
    worked out the same way, so a lost exclusion puts the window in a group
    it must stay out of. The generator stops if the exclusion's sample does
    not also match the rule's other fields.
  - Title-only groups are matched as part of the keymaps that use them,
    and are covered there; their membership is checked below.
- **Group membership** (groups.md). A case only shows that its rule's
  window lands in the right groups, so a rule added to a shipped group that
  no sample hits would pass. The generator also writes `groups.rules`:
  every rule of every group, app and title, one per line, as the group's
  name and `<field>=<pattern>` for each of the rule's `app`, `not_app`,
  `title` and `not_title` fields, tab-separated. In an app group, a rule's
  `app` is split on its top-level `|` (not inside `(…)` or `[…]`, not
  escaped) into one rule per alternative, each keeping the other three
  fields; those are kept whole. A title group's patterns are split the
  same way, each alternative a rule with only `title`; a title group rule
  with any other field stops the generator.
  `crates/cabbie/tests/inventory_groups.rs` flattens the compiled shipped
  groups the same way, expanding `@group` references, and requires each
  group to hold exactly the same rules, no more, no fewer and none twice,
  and the same groups to exist. So groups.toml may write Remmina's two
  rules as one alternation, or `browsers` through the two family groups,
  and still compare equal, while a pattern added to
  `thunderbird_compose_titles` fails.

Case ids are `<section id>/<combo>[#test n][/suffix]`, and
`groups.<group>/<rule n>[/not-app|/not-title]` for groups.

## Structure

The cases play each section's positive Test context only, so they cannot
see a `when` that is too broad (a lost `feature`, `kbtype`, `numlock` or
`not_title`, or an extra context). The generator also writes
`crates/cabbie/tests/inventory/structure/`: every section as a table in its
slot file, in position order, named by its section id, with the section's
Context as its `when` (`U+XXXX` written as the character) and one entry per
row. A keymap entry is the row's combo (and its `RawCtrl` twin, for a G3
row) with `"ignore"`; a modmap entry is the row's target.

`crates/cabbie/tests/inventory_structure.rs` loads that tree over the
shipped one, so it replaces every shipped keymap and modmap file and both
compile against the same settings and groups. It names each shipped table
by the `# <section id>` comment that opens its block (a table with no
comment of its own continues the section before it), skips empty keymaps
(placeholders such as `20-user-hardware.toml`'s first table), and requires
the same tables in the same files and order, the same compiled `when`
(compared by its `Debug` form), and the same combos or modmap targets.
Actions are not compared there; the cases' `action` check covers them.

- The role sections (`modmaps/40-roles.toml`) are built into cabbie
  (keys.md, Roles), so their file is empty in both trees.
- `[[structure]]` entries in `overrides.toml` replace a section's tables
  where the shipped tree writes it differently on purpose, each with its
  reason. There is one: `modmaps.esc-and-lctrl`, split by context as its
  row's Effect and keys.md describe.
- An override may only split its section by context, and names in
  `literal` the context whose table keeps the rows' targets as the rows
  write them. The generator refuses it unless:
  - every table has the section's kind (`keymap`, `modmap` or
    `multipurpose`), the section's Context apart from `context` (compared
    as written, so list order counts), and the section's map keys;
  - the tables' contexts together are the section's;
  - every multipurpose entry has its row's `tap`;
  - exactly one table takes in the `literal` context (a table with no
    `context` takes in all of them), and each of its entries equals the
    section's: the row's whole target, so a multipurpose `tap` and `hold`.
    The other tables may change a target; that is what the split is for.
    For `modmaps.esc-and-lctrl` the `gui` table must hold
    `{ raw = "LEFTCTRL" }`, as the row writes, and the terminal table may
    hold the `Ctrl` role.

  So a changed Context, row or row target (`raw(RightCtrl)` or `role(Ctrl)`
  in that row) stops the generator instead of passing the override over;
  update the override to match, or drop it.

## Case format

`<inventory file>.cases`, one item per line, `#` lines are comments:

```
case browsers.firefox/Cmd-1      starts a case
note <text>                      why the expectation differs from the row
app <class>                      wm_class and app_id
title <title>
kbtype apple|windows|ibm|chromebook
desktop <name> / distro <id> / desktop_version <n>
setting <name>=<value>           also sets option_chars=off by default
feature <name>=off
state <name>=<value>             state before the first step
taps <n>                         multitap count
step <combo>                     Mac combo, keys:A+B, hold:A+B, or groups:
expect <tokens>|none             report tokens joined with ", "
state_after <name>=<value>
action <config syntax>           deciding entry's action (keymap rows)
end
```

Non-ASCII text is written `\u{hex}`, and a backslash as `\\`.

## Overrides and expected failures

- `overrides.toml` replaces the expectation of a named case where cabbie
  differs from the inventory on purpose. Each entry carries its reason:
  - the G11 `multi_lang` divergence (keys-defaults.md, Intentional
    divergences 6);
  - inventory slips, each decided by the inventory's own precedence rule and
    filed as an M9 question.

  It also holds cabbie's wording for the font notification. An override
  of a keymap case must also give its `action`.
- `crates/cabbie/tests/inventory/expected-failures.txt` lists cases the
  shipped tree cannot pass yet, each with its reason. The runner requires
  each of them to fail. One that starts passing fails the test until it is
  taken off the list. Never edit a generated expectation to make a case
  pass.
