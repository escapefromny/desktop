"""The structure tree: the inventory's sections as keymap and modmap files.

For every section it writes, in the section's slot file and in position
order, a table named by the section id with the section's Context as its
`when` and one entry per row: the row's combo with `"ignore"` for a keymap
(and its `RawCtrl` twin, for a row that also matches a Ctrl with no role),
the row's target for a modmap. `crates/cabbie/tests/inventory_structure.rs`
loads it over the shipped tree's settings and groups and checks each
shipped table against the table of the same section: same file and order,
same compiled `when`, same combos (README.md, Structure).
"""

import re
import tomllib

import cases
import expect
import notation
import show

# Slots whose sections cabbie builds in instead of shipping as tables: the
# role tables (keys.md, Roles). Their file ships empty, and so does the
# structure tree's.
BUILT_IN_SLOTS = {"modmaps/40-roles.toml": "the role tables are built into cabbie (keys.md, Roles)"}


class StructureError(Exception):
    pass


def context_value(v):
    """A Context value with `U+XXXX` strings written as their characters."""
    if isinstance(v, str) and re.fullmatch(r"U\+[0-9A-F]{4,6}", v):
        return notation.code_points(v)
    if isinstance(v, list):
        return [context_value(x) for x in v]
    if isinstance(v, dict):
        return {k: context_value(x) for k, x in v.items()}
    return v


def target(t, where):
    kind = t[0]
    if kind == "key":
        return show.quoted(expect.key_name(t[1]))
    if kind == "role":
        return show.quoted(t[1])
    if kind == "raw":
        return f"{{ raw = {show.quoted(expect.key_name(t[1]))} }}"
    raise StructureError(f"{where}: `{t}` is not a modmap target")


def table(sec):
    """The section as TOML lines."""
    where = f"{sec.file}: `{sec.id}`"
    if sec.slot.startswith("keymaps/"):
        kind = "keymap"
        entries = []
        for r in sec.rows:
            entries.append((show.quoted(r.combo), '"ignore"'))
            if cases.G3_NOTE in r.why:
                # The row's twin for a Ctrl with no role (gaps.md G3).
                entries.append((show.quoted(cases.raw_twin(r.combo)), '"ignore"'))
    elif sec.slot.startswith("modmaps/"):
        targets = [notation.parse_target(r.output) for r in sec.rows]
        multi = {t[0] == "multipurpose" for t in targets}
        if len(multi) != 1:
            raise StructureError(f"{where}: mixes multipurpose and plain rows")
        kind = "multipurpose" if multi == {True} else "modmap"
        entries = []
        for r, t in zip(sec.rows, targets):
            if kind == "multipurpose":
                tap = show.quoted(expect.key_name(t[1]))
                value = f"{{ tap = {tap}, hold = {target(t[2], where)} }}"
            else:
                value = target(t, where)
            entries.append((expect.key_name(r.combo), value))
    else:
        raise StructureError(f"{where}: slot `{sec.slot}` is not a keymap or modmap file")
    lines = [f"# {sec.id}", f"[[{kind}]]", f"name = {show.quoted(sec.id)}"]
    if sec.context:
        lines.append(f"when = {show.toml_value(context_value(sec.context))}")
    lines.append(f"[{kind}.map]")
    lines.extend(f"{k} = {v}" for k, v in entries)
    return lines


def contexts(when):
    """The contexts a `when` names, or None when it names none (any)."""
    if "context" not in when:
        return None
    c = when["context"]
    return {c} if isinstance(c, str) else set(c)


def check_override(sec, doc, where, literal):
    """An override may only split its section by context, so it must say
    what the section says apart from that split:

    - every table has the section's kind, its `when` minus `context` and its
      map keys, and the tables' contexts together are the section's;
    - every multipurpose entry has the section row's `tap`;
    - the one table whose contexts take in `literal` (a table with no
      `context` takes in every context) has each row's target as the row
      writes it: its whole entry, `tap` and `hold`, equals the section's.
      The other tables may change a target; that is the split.

    A changed Context, row or row target therefore refuses the override
    instead of passing it over."""
    ((kind, (want,)),) = tomllib.loads("\n".join(table(sec))).items()
    if not isinstance(literal, str) or not literal:
        raise StructureError(f"{where}: no `literal` context, the one whose table keeps the rows' targets")
    want_when = want.get("when", {})
    rest = {k: v for k, v in want_when.items() if k != "context"}
    union = set()
    keeps = []
    for k, tables in doc.items():
        if k != kind:
            raise StructureError(f"{where}: `{k}` tables, the section gives `{kind}`")
        for t in tables:
            when = t.get("when", {})
            got = {k2: v for k2, v in when.items() if k2 != "context"}
            if got != rest:
                raise StructureError(f"{where}: `when` {got} besides context, the section's Context gives {rest}")
            entries = t.get("map", {})
            if set(entries) != set(want["map"]):
                raise StructureError(f"{where}: map keys {sorted(entries)}, the section's rows give {sorted(want['map'])}")
            if kind == "multipurpose":
                for key, v in entries.items():
                    tap = v.get("tap") if isinstance(v, dict) else None
                    if tap != want["map"][key]["tap"]:
                        raise StructureError(f"{where}: `{key}` taps {tap!r}, the section's row taps {want['map'][key]['tap']!r}")
            c = contexts(when)
            if c is None or literal in c:
                keeps.append(t)
            union = None if union is None or c is None else union | c
    if union != contexts(want_when):
        raise StructureError(f"{where}: contexts {union}, the section's Context gives {contexts(want_when)}")
    if len(keeps) != 1:
        raise StructureError(f"{where}: {len(keeps)} tables take in the `{literal}` context, it must be one")
    for key, v in keeps[0]["map"].items():
        if v != want["map"][key]:
            raise StructureError(f"{where}: `{key}` in the `{literal}` table is {v}, the section's row gives {want['map'][key]}")


def override_lines(sec, o):
    """A `[[structure]]` override's tables for `sec`, checked."""
    where = f"structure override for `{sec.id}`"
    try:
        doc = tomllib.loads(o["tables"])
    except (KeyError, tomllib.TOMLDecodeError) as e:
        raise StructureError(f"{where}: no TOML `tables`: {e}") from e
    names = [t.get("name") for kind in doc.values() for t in kind]
    if not names or any(n != sec.id for n in names):
        raise StructureError(f"{where}: every table must be named `{sec.id}`, found {names}")
    if not o.get("reason"):
        raise StructureError(f"{where}: no reason")
    check_override(sec, doc, where, o.get("literal"))
    reason = " ".join(o["reason"].split())
    return [f"# {sec.id}", f"# Override: {reason}."] + o["tables"].strip().splitlines()


def files(sections, rev, overrides=()):
    """{slot: text} for every slot the sections name, sections in position
    order. `rev` is the inventory revision, for the header. `overrides` are
    overrides.toml's `[[structure]]` entries."""
    sections = list(sections)
    by_id = {o["section"]: o for o in overrides}
    unknown = set(by_id) - {s.id for s in sections}
    if unknown or len(by_id) != len(overrides):
        raise StructureError(f"structure overrides name no section or repeat one: {sorted(unknown)}")
    by_slot = {}
    for s in sorted(sections, key=lambda s: (s.slot, s.position)):
        by_slot.setdefault(s.slot, []).append(s)
    out = {}
    for slot, secs in by_slot.items():
        if not re.fullmatch(r"(keymaps|modmaps)/[\w.-]+\.toml", slot) or ".." in slot:
            raise StructureError(f"slot `{slot}` is not a keymap or modmap file")
        head = [f"# generated by tools/inventory-tests/generate.py from keys-inventory at {rev}; do not edit", "#"]
        if slot in BUILT_IN_SLOTS:
            ids = ", ".join(s.id for s in secs)
            out[slot] = "\n".join(head + [f"# Empty: {BUILT_IN_SLOTS[slot]}.", f"# Sections: {ids}."]) + "\n"
            continue
        blocks = [head[0]]
        for s in secs:
            blocks.append("\n".join(override_lines(s, by_id[s.id]) if s.id in by_id else table(s)))
        out[slot] = "\n\n".join(blocks) + "\n"
    return out
