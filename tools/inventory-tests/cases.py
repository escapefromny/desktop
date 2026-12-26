"""Turns inventory sections into test cases.

A case is a dict: id, context (app, title, kbtype, settings, features_off,
state, desktop, distro, desktop_version), taps, steps [(step, expected)],
and state_after {name: value}. See README.md for how each kind of row is
tested.
"""

import re

import expect
import notation
import show

# The key pressed with a modifier key to see which role or output it has.
# No shipped keymap maps F5 in the apps the role and modmap tests use, so
# the result is the role's default output.
PROBE_KEY = "F5"

ROLE_MODS = {"Cmd": "Ctrl", "RCmd": "Ctrl", "Option": "Alt", "ROption": "AltGr"}
G3_NOTE = "Also matches a Ctrl with no role"
SHADOW_RE = re.compile(r"Shadowed under test (\d) by `([^`]+)`")


class CaseError(Exception):
    pass


def compile_groups(groups):
    out = {}
    for name, g in groups.items():
        if g["kind"] == "app":
            pats = [r for r in g["rules"] if isinstance(r, str)]
            out[name] = [re.compile(p, re.I) for p in pats]
    return out


def matches(pats, app):
    return any(p.fullmatch(app) for p in pats)


def context_of(app, groups):
    if matches(groups["remotes"], app):
        return "remote"
    if matches(groups["terminals"], app):
        return "terminal"
    return "gui"


def role_mod(role, ctx):
    if role in ROLE_MODS:
        return ROLE_MODS[role]
    if role in ("Ctrl", "RCtrl"):
        return "Super" if ctx == "gui" else "Ctrl"
    raise CaseError(f"no default output for role `{role}`")


def target_mod(target, ctx):
    kind, name = target[0], target[1]
    if kind == "role":
        return role_mod(name, ctx)
    if kind == "raw":
        return expect.KEY_MOD[expect.key_name(name)]
    raise CaseError(f"`{target}` is not a modifier target")


def state_value(v):
    """A test's state value: `U+00B4` notation becomes the character."""
    if isinstance(v, str) and v.startswith("U+"):
        return notation.code_points(v)
    return v


def base_context(test):
    ctx = {
        "app": test["app"],
        "title": test.get("title", ""),
        "kbtype": test.get("kbtype", "apple"),
        "settings": {"option_chars": "off"},
        "features_off": list(test.get("features_off", [])),
        "state": {k: state_value(v) for k, v in test.get("state", {}).items()},
        "desktop": test.get("desktop", ""),
        "distro": test.get("distro", ""),
        "desktop_version": test.get("desktop_version", ""),
    }
    ctx["settings"].update(test.get("setting", {}))
    unknown = set(test) - {"app", "title", "kbtype", "setting", "features_off", "state", "desktop", "distro", "desktop_version"}
    if unknown:
        raise CaseError(f"unknown test keys {sorted(unknown)}")
    return ctx


def full_state(ctx):
    state = {"enter_rename": True, "deadkey": ""}
    state.update(ctx["state"])
    return state


def checked_state(before, after, written):
    """The state a case checks afterwards: every variable the action wrote,
    even with the value it started with, and any other that changed."""
    return {k: v for k, v in after.items() if k in written or before.get(k) != v}


def opposite_start(ctx, action, raw, taps, notify_text):
    """The context to play a keymap case in: `ctx`, with every boolean the
    action writes with the value it starts with preset to the opposite, so
    the case's `state_after` fails when the write is lost. A variable the
    section's Test sets keeps its value, and so does every variable when the
    opposite start would take a branch that no longer writes it. Other
    variables are left alone: `deadkey` selects keymaps, so another start
    value tests another row."""
    state = full_state(ctx)
    _, after, written = expect.play_writes(action, state, raw, taps, notify_text)
    flip = {k: not after[k] for k in sorted(written) if isinstance(after[k], bool) and after[k] == state[k] and k not in ctx["state"]}
    if not flip:
        return ctx
    flipped = {**ctx, "state": {**ctx["state"], **flip}}
    _, after, written = expect.play_writes(action, full_state(flipped), raw, taps, notify_text)
    if any(k not in written or after[k] == v for k, v in flip.items()):
        return ctx
    return flipped


def case(cid, ctx, steps, state_after=None, taps=1, action=None):
    c = {"id": cid, "context": ctx, "taps": taps, "steps": steps, "state_after": state_after or {}}
    if action is not None:
        c["action"] = action
    return c


def physical_cases(sec, t, ctx, row, where, app_ctx):
    """Cases for a role or modmap row: the physical key alone, or with the
    probe key."""
    key = expect.key_name(row.combo)
    target = notation.parse_target(row.output)
    kind = target[0]
    if kind == "key":
        out = expect.key_name(target[1])
        return [case(f"{where}", ctx, [(f"keys:{key}", [out])])]
    if kind in ("role", "raw"):
        m = target_mod(target, app_ctx)
        return [case(where, ctx, [(f"keys:{key}+{PROBE_KEY}", [f"{m}-{PROBE_KEY}"])])]
    tap, hold = target[1], target[2]
    tap_key = expect.key_name(tap)
    m = target_mod(hold, app_ctx)
    return [
        case(f"{where}/tap", ctx, [(f"keys:{key}", [tap_key])]),
        case(f"{where}/hold", ctx, [(f"hold:{key}+{PROBE_KEY}", [f"{m}-{PROBE_KEY}"])]),
    ]


def shadow_row(sections, sec_id, combo):
    """The row of section `sec_id` that takes `combo`: the same combo, or
    the either-side form of a one-sided role."""
    sec = sections.get(sec_id)
    if sec is None:
        raise CaseError(f"unknown shadowing section `{sec_id}`")
    forms = [combo, re.sub(r"\b[LR](Option|Cmd|Ctrl|Shift)\b", r"\1", combo)]
    for f in forms:
        for r in sec.rows:
            if r.combo == f:
                return r
    raise CaseError(f"`{sec_id}` has no row for `{combo}`")


def raw_twin(combo):
    parts = combo.split("-")
    if "Cmd" not in parts[:-1]:
        raise CaseError(f"`{combo}` has no side-less Cmd to write as RawCtrl")
    return "-".join("RawCtrl" if p == "Cmd" else p for p in parts)


def keymap_cases(sec, t, ctx, row, where, sections, notify_text):
    out_text = row.output
    for m in SHADOW_RE.finditer(row.why):
        if int(m.group(1)) == t + 1:
            out_text = shadow_row(sections, m.group(2), row.combo).output
    action = notation.parse(out_text)
    forms = [(row.combo, ())]
    if G3_NOTE in row.why:
        forms.append((raw_twin(row.combo), ("Ctrl",)))
    cases = []

    def add(cid, combo, raw, taps, shown):
        c_ctx = opposite_start(ctx, action, raw, taps, notify_text)
        state = full_state(c_ctx)
        toks, after, written = expect.play_writes(action, state, raw, taps, notify_text)
        cases.append(case(cid, c_ctx, [(combo, toks)], checked_state(state, after, written), taps, shown))

    for combo, raw in forms:
        suffix = "" if not raw else "/raw-ctrl"
        if action[0] == "multitap":
            for n in range(1, len(action[1]) + 1):
                item = action[1][n - 1]
                if item[0] == "context_report":
                    continue  # typed context report: see the named test
                add(f"{where}{suffix}/taps-{n}", combo, raw, n, show.action(item, notify_text))
            continue
        add(f"{where}{suffix}", combo, raw, 1, show.action(action, notify_text))
    return cases


def section_cases(sec, sections, groups, notify_text):
    cases = []
    physical = sec.slot.startswith("modmaps/")
    for t, test in enumerate(sec.tests):
        ctx = base_context(test)
        app_ctx = context_of(ctx["app"], groups)
        for row in sec.rows:
            where = f"{sec.id}/{row.combo}"
            if len(sec.tests) > 1:
                where += f"#{t + 1}"
            if physical:
                cases.extend(physical_cases(sec, t, ctx, row, where, app_ctx))
            else:
                cases.extend(keymap_cases(sec, t, ctx, row, where, sections, notify_text))
    return cases


def apply_overrides(cases, overrides):
    """Replaces the expectation of every case an override names. Every
    override must name a generated case."""
    by_id = {c["id"]: c for c in cases}
    for o in overrides:
        c = by_id.get(o["id"])
        if c is None:
            raise CaseError(f"override for unknown case `{o['id']}`")
        if len(c["steps"]) != 1:
            raise CaseError(f"override for multi-step case `{o['id']}`")
        if "action" in c and "action" not in o:
            raise CaseError(f"override for keymap case `{o['id']}` must give its `action`")
        step, _ = c["steps"][0]
        c["steps"][0] = (step, list(o["expect"]))
        if "action" in o:
            c["action"] = o["action"]
        c["note"] = o["reason"]
