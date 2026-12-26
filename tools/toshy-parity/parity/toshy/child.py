"""The loader process: loads the reference config under the sandbox and
writes every case (context, steps, the reference's effect) as JSON.

Run only by parity.cli, as
`python3 -I -B -c <bootstrap> <request.json>`; the request names the
output file.
"""

import json
import sys

from .. import notation
from . import contexts as C
from . import sandbox, simulate, stubs
from .loader import LoadError, load


def device_for(kbtype):
    # A type word in the name is what a keymapper with name-based type
    # detection reads; the engine still checks the type it got.
    return f"cabbie-test {kbtype} keyboard"


class Builder:
    def __init__(self, engine, req):
        self.e = engine
        self.req = req
        self.contexts, self.cases = [], []
        self.unreachable = set()     # (rule, held, key) no Mac shortcut reaches
        self.errors = {}

    def context(self, app, title, kbtype, multi_lang=False, numlock=False, probe=False):
        settings = dict(self.req.get("toshy_settings") or {})
        if multi_lang:
            settings["multi_lang"] = True
        ctx = simulate.Ctx(device_name=device_for(kbtype), wm_class=app, wm_name=title,
                           numlock_on=numlock)
        kind = self.e.prepare(ctx, kbtype, self.req.get("features_off") or (), settings)
        for err in self.e.errors:
            self.errors[err] = self.errors.get(err, 0) + 1
        info = {"app": app, "title": title, "kbtype": kbtype, "device": ctx.device_name,
                "numlock": numlock, "multi_lang": multi_lang, "kind": kind,
                "forced": self.e.forced, **(self.req.get("env") or {})}
        self.contexts.append(info)
        index = len(self.contexts) - 1
        if kind == notation.REMOTE:
            self._remote_steps(index)
        else:
            self._mac_steps(index, kind)
        if probe:
            self._probes(index)
        return kind

    def _add(self, index, steps, eff, taps=1, probe=False):
        if eff.taps is not None:
            for n, level in eff.taps.items():
                self._add(index, steps, level, taps=n, probe=probe)
            return
        self.cases.append({"ctx": index, "steps": steps, "taps": taps, "probe": probe,
                           "toshy": eff.as_json()})

    def _entries(self, with_rule=False):
        rules = self.e.rules if self.req.get("all_shortcuts") else self.e.active
        for rule in rules:
            if rule.kind == "keymap":
                for entry in rule.table:
                    yield (rule.index, entry) if with_rule else entry

    def _mac_steps(self, index, kind):
        seen = set()
        for rule, (held, key) in self._entries(with_rule=True):
            try:
                names = {self.e.name(k) for k in held}
                key_label = self.e.name(key)
            except simulate.Unsupported:
                self.unreachable.add((rule, held, key))
                continue
            roles = notation.roles_for_keys(names, kind)
            if roles is None:
                self.unreachable.add((rule, held, key))
                continue
            step = notation.mac_step(roles, key_label)
            if step in seen:
                continue
            seen.add(step)
            press = notation.keys_for_roles(roles, kind)
            eff = self.e.press({self.e.code(k) for k in press}, key)
            self._add(index, [step], eff)
            if eff.state_changed and self.req.get("sequences", True):
                self._sequences(index, kind, step, press, key)

    def _remote_steps(self, index):
        seen = set()
        for rule, (held, key) in self._entries(with_rule=True):
            codes = sorted(held) + [key]
            try:
                step = "keys:" + "+".join(self.e.name(k) for k in codes)
            except simulate.Unsupported:
                self.unreachable.add((rule, held, key))
                continue
            if step not in seen:
                seen.add(step)
                self._add(index, [step], self.e.physical(codes))

    def _probes(self, index):
        probe = self.e.code(self.req.get("probe_key", "J"))
        sources = set(self.e.code(k) for k in notation.MODIFIER_KEYS | {"CAPSLOCK"})
        for rule in self.e.rules:
            if rule.kind in ("modmap", "multipurpose"):
                sources.update(int(k) for k in rule.mappings if simulate.is_key(k))
        for s in sorted(sources):
            name = self.e.name(s)
            self._add(index, [f"keys:{name}"], self.e.physical([s]), probe=True)
            if name in notation.MODIFIER_KEYS or self.e.modmap(s)[2] is not None \
                    or self.e.name(self.e.modmap(s)[0]) in notation.MODIFIER_KEYS:
                step = f"keys:{name}+{self.e.name(probe)}"
                self._add(index, [step], self.e.physical([s, probe]), probe=True)

    def _sequences(self, index, kind, step, press, key):
        """Two-step cases after a step that changed the config's state: the
        same step again, and every shortcut of a rule the new state made
        active."""
        e = self.e
        base_active, base_snapshot = e.active, e.snapshot
        before = set(self._entries())
        e.press_keep({e.code(n) for n in press}, key)
        e.reactivate()
        candidates = [(press, key)]
        for held, k in self._entries():
            if (held, k) in before:
                continue
            try:
                roles = notation.roles_for_keys({e.name(h) for h in held}, kind)
            except simulate.Unsupported:
                continue
            if roles is not None:
                candidates.append((notation.keys_for_roles(roles, kind), k))
        seen = set()
        for names, k in candidates:
            second = notation.mac_step(notation.roles_for_keys(names, kind), e.name(k))
            if second not in seen:
                seen.add(second)
                self._add(index, [step, second], e.press({e.code(n) for n in names}, k))
        e.active, e.snapshot = base_active, base_snapshot
        e.restore()


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    with open(argv[0], encoding="utf-8") as f:
        req = json.load(f)
    out = {"ok": False}
    try:
        stubs.ENV_OVERRIDES.update({k: v for k, v in (req.get("toshy_env") or {}).items()})
        sandbox.install(req["scratch"])
        loaded = load(req["ref_root"], req["config"], req["scratch"])
        with open(req["key_header"], encoding="utf-8") as f:
            names = notation.kernel_key_names(f.read())
        engine = simulate.Engine(loaded.g, loaded.rules, names)
        out = run(engine, loaded, req)
    except (LoadError, OSError, ValueError) as e:
        out = {"ok": False, "error": str(e)}
    out["blocked"] = sorted(set(sandbox.BLOCKED))
    with open(req["output"], "w", encoding="utf-8") as f:
        json.dump(out, f)
    return 0 if out.get("ok") else 1


def run(engine, loaded, req):
    b = Builder(engine, req)
    # One evaluation first, so the config's cached context exists.
    engine.prepare(simulate.Ctx(device_name=device_for("apple"), wm_class=C.GENERIC_APP, wm_name=""),
                   "apple")
    kbtypes = [k for k in engine.kbtypes() if not req.get("kbtypes") or k in req["kbtypes"]]
    if not kbtypes:
        raise ValueError("the config defines no keyboard types the request selects")
    app_list = C.apps(loaded.match_calls)
    if req.get("apps"):
        wanted = {a.casefold() for a in req["apps"]}
        app_list = [a for a in app_list if a[0].casefold() in wanted or a[0] == C.GENERIC_APP]
    reduced = req.get("reduced", False)
    probe_apps = {}
    for app, title in app_list:
        for kbtype in (kbtypes[:1] if reduced else kbtypes):
            kind = b.context(app, title, kbtype)
            if not title and kind not in probe_apps:
                probe_apps[kind] = app
        if reduced and len(probe_apps) == len(notation.KINDS):
            break
    if not reduced:
        for app in probe_apps.values():
            for kbtype in kbtypes:
                for ml in (False, True):
                    b.context(app, "", kbtype, multi_lang=ml, probe=True)
        b.context(C.GENERIC_APP, "", kbtypes[0], numlock=True)
    _mark_multi_lang(b)
    rules = loaded.rules
    return {"ok": True, "contexts": b.contexts, "cases": b.cases,
            "kbtypes": kbtypes, "features": engine.features(),
            "env_values": C.env_values(loaded.tree) if not reduced else {},
            "rules": {"keymap": sum(r.kind == "keymap" for r in rules),
                      "modmap": sum(r.kind == "modmap" for r in rules),
                      "multipurpose": sum(r.kind == "multipurpose" for r in rules),
                      "generated": sum(r.generated for r in rules)},
            "rule_names": [r.name for r in rules],
            "unreachable": len(b.unreachable), "condition_errors": b.errors}


def _mark_multi_lang(b):
    """Flags multi_lang cases whose reference result differs from the same
    steps when multi_lang is disabled."""
    def key(c):
        ctx = b.contexts[c["ctx"]]
        return (ctx["app"], ctx["title"], ctx["kbtype"], ctx["numlock"], tuple(c["steps"]), c["taps"])
    off = {key(c): c["toshy"]["tokens"] for c in b.cases if not b.contexts[c["ctx"]]["multi_lang"]}
    for c in b.cases:
        if b.contexts[c["ctx"]]["multi_lang"]:
            c["multi_lang_quirk"] = off.get(key(c)) != c["toshy"]["tokens"]
