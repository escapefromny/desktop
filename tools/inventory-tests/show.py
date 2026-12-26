"""Inventory actions and contexts written in cabbie's config syntax.

`action()` writes a parsed inventory action the way `cabbie test` prints
the deciding entry on its `keymap:` line (cabbie-config's `Action::show`):
chords in canonical form (modifiers in the order Ctrl Alt Shift Super
AltGr, the key's kernel name), tables with their keys in documented order,
strings quoted with TOML escapes. The runner compares it with the report,
so a `bind` that became a plain chord, or a lost `set`, fails its case.

`toml_value()` writes a `Context:` table as a TOML inline value, for the
structure tree (README.md, Structure).
"""

import expect

MOD_ORDER = ["Ctrl", "Alt", "Shift", "Super", "AltGr"]


class ShowError(Exception):
    pass


def quoted(s):
    """`s` as a TOML basic string, escaped as `Action::show` escapes it."""
    out = ['"']
    for c in s:
        if c == '"':
            out.append('\\"')
        elif c == "\\":
            out.append("\\\\")
        elif c == "\n":
            out.append("\\n")
        elif c == "\t":
            out.append("\\t")
        elif c == "\r":
            out.append("\\r")
        elif ord(c) < 0x20 or 0x7F <= ord(c) < 0xA0:
            out.append(f"\\u{ord(c):04X}")
        else:
            out.append(c)
    out.append('"')
    return "".join(out)


def chord_text(a):
    _, mods, key = a
    return "-".join([m for m in MOD_ORDER if m in mods] + [expect.key_name(key)])


def literal(s):
    """A text or set literal: one starting with `$` is written `$$…`."""
    return quoted(f"${s}" if s.startswith("$") else s)


def rearm_bind(items):
    """`[set(v=true), bind(X)]`, which the shipped tree writes as a latch so
    the bound chord still repeats (keys.md, Key repeat: sequences never
    repeat): if `v` is false the inner latch binds and toggles it to true.
    Returns the latch's text, or None for any other sequence."""
    if len(items) != 2 or items[0][0] != "set" or items[0][2] is not True or items[1][0] != "bind":
        return None
    var = quoted(items[0][1])
    b = action(items[1])
    inner = f"{{ latch = {var}, on = {b}, off = {b}, then = \"toggle\" }}"
    return f"{{ latch = {var}, on = {b}, off = {inner}, then = \"keep\" }}"


def action(a, notify_text=""):
    """`a` (a notation.parse result) in canonical config syntax."""
    kind = a[0]
    if kind == "chord":
        return quoted(chord_text(a))
    if kind == "seq":
        rearm = rearm_bind(a[1])
        if rearm is not None:
            return rearm
        return "[" + ", ".join(action(x, notify_text) for x in a[1]) + "]"
    if kind == "multitap":
        return "{ multitap = [" + ", ".join(action(x, notify_text) for x in a[1]) + "] }"
    if kind == "bind":
        return f"{{ bind = {quoted(chord_text(a[1]))} }}"
    if kind == "sleep":
        return f"{{ sleep_ms = {a[1]} }}"
    if kind == "text":
        return f"{{ text = {literal(a[1])} }}"
    if kind == "unicode":
        return f"{{ unicode = {literal(a[1])} }}"
    if kind == "unicode_state":
        return f"{{ unicode = {quoted('$' + a[1])} }}"
    if kind in ("ignore", "launcher"):
        return quoted(kind)
    if kind == "set":
        v = a[2]
        value = ("true" if v else "false") if isinstance(v, bool) else literal(v)
        return f"{{ set = {quoted(a[1])}, value = {value} }}"
    if kind == "latch":
        _, var, on, off, then = a
        return f"{{ latch = {quoted(var)}, on = {action(on, notify_text)}, off = {action(off, notify_text)}, then = {quoted(then)} }}"
    if kind == "builtin":
        return f"{{ builtin = {quoted(a[1])} }}"
    if kind == "log":
        return '{ builtin = "log_context" }'
    if kind == "context_report":
        return '{ builtin = "type_context" }'
    if kind == "notify":
        return f"{{ notify = {quoted(notify_text)} }}"
    raise ShowError(f"cannot write {a!r}")


def toml_value(v):
    """A parsed TOML value (str, bool, int, list, dict) as TOML text."""
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, str):
        return quoted(v)
    if isinstance(v, list):
        return "[" + ", ".join(toml_value(x) for x in v) + "]"
    if isinstance(v, dict):
        if not v:
            return "{}"
        return "{ " + ", ".join(f"{k} = {toml_value(x)}" for k, x in v.items()) + " }"
    raise ShowError(f"cannot write {v!r} as TOML")
