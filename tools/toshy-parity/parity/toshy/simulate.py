"""Evaluating a loaded reference config the way its keymapper would.

For a context, every rule condition is evaluated once; conditions that
refresh the config's cached context (they rebind its globals) run first,
as the keymapper's own trigger rule does. A key press then goes through
the modmaps (first active one holding the key wins, then the unconditional
one), the multipurpose modmaps, and the keymaps (first active one holding
the exact held keys and key wins). The result is written as `cabbie test`
output tokens.
"""

import dis

from .. import notation
from . import api as A
from . import stubs
from .actions import Actions, Effect, Unsupported, is_key


class Ctx:
    """The window and keyboard context the config's conditions read."""

    def __init__(self, *, device_name, wm_class, wm_name, numlock_on=False, capslock_on=False):
        self.device_name = device_name
        self.wm_class = wm_class
        self.wm_name = wm_name
        self.numlock_on = numlock_on
        self.capslock_on = capslock_on

    def __getattr__(self, name):
        if name.startswith("__"):
            raise AttributeError(name)
        return stubs.Inert()


class Engine(Actions):
    def __init__(self, g, rules, key_names):
        self.g = g
        self.rules = rules
        self.names = key_names              # code -> kernel name
        self.codes = {n: c for c, n in key_names.items()}
        self.refreshers = None

    # --- context -----------------------------------------------------------

    def _call_when(self, rule, ctx):
        if rule.when is None:
            return True
        try:
            return bool(rule.when(ctx))
        except Exception as e:          # a condition that fails is not active
            self.errors.append(f"{rule.kind} {rule.name!r}: {type(e).__name__}: {e}")
            return False

    def _find_refreshers(self, ctx):
        """Conditions that write the config's globals: they rebind one when
        called, or their code assigns globals (a second trigger finds the
        values already in place)."""
        self.refreshers = []
        for rule in self.rules:
            before = dict(self.g)
            self._call_when(rule, ctx)
            rebound = any(k not in before or before[k] is not v for k, v in self.g.items())
            if rebound or _stores_globals(rule.when):
                self.refreshers.append(rule)

    def prepare(self, ctx, kbtype, features_off=(), settings=None):
        """Evaluates every condition for `ctx`. Returns the context kind."""
        self.errors = []
        self.ctx = ctx
        self.kbtype = kbtype
        self.features_off = set(features_off)
        for inst in stubs.INSTANCES:
            for k, v in (settings or {}).items():
                if k in type(inst).DEFAULTS:
                    setattr(inst, k, v)
        if self.refreshers is None:
            self._find_refreshers(ctx)
        return self.reactivate()

    def reactivate(self):
        """Re-evaluates every condition in the config's current state, as
        the keymapper does on each key press, and makes that state the one
        `restore` returns to."""
        ctx = self.ctx
        refreshed = {id(r) for r in self.refreshers if self._call_when(r, ctx)}
        self.forced = []
        for name in list(self.g):
            if name.startswith("ctx_kbd_is_"):
                want = name[len("ctx_kbd_is_"):] == self.kbtype
                if bool(self.g[name]) != want:
                    self.forced.append(name)
                self.g[name] = want
            elif name.startswith("ctx_ovl_"):
                self.g[name] = name[len("ctx_ovl_"):] not in self.features_off
        refreshers = {id(r) for r in self.refreshers}
        self.active = [r for r in self.rules
                       if id(r) in refreshed
                       or (id(r) not in refreshers and self._call_when(r, ctx))]
        self.snapshot = dict(self.g)
        if self.g.get("ctx_app_is_remote"):
            return notation.REMOTE
        if self.g.get("ctx_app_is_terminal"):
            return notation.TERMINAL
        return notation.GUI

    def kbtypes(self):
        return sorted(n[len("ctx_kbd_is_"):] for n in self.g if n.startswith("ctx_kbd_is_"))

    def features(self):
        return sorted(n[len("ctx_ovl_"):] for n in self.g if n.startswith("ctx_ovl_"))

    def restore(self):
        """Puts the config's globals back to how `prepare` left them; True
        when something had rebound one."""
        changed = any(k not in self.snapshot or self.snapshot[k] is not v
                      for k, v in self.g.items())
        if changed:
            for k in [k for k in self.g if k not in self.snapshot]:
                del self.g[k]
            self.g.update(self.snapshot)
        return changed

    # --- lookups -----------------------------------------------------------

    def code(self, name):
        try:
            return self.codes[name]
        except KeyError:
            raise Unsupported(f"no kernel key named {name}") from None

    def name(self, code):
        try:
            return self.names[int(code)]
        except KeyError:
            raise Unsupported(f"no kernel name for key code {int(code)}") from None

    def lookup(self, held, key):
        for rule in self.active:
            if rule.kind == "keymap":
                hit = rule.table.get((held, key))
                if hit is not None:
                    return rule, hit[0]
        return None, None

    def modmap(self, inkey):
        """(key after the modmaps, tap key, hold key) for a physical key
        code; tap and hold are None unless a multipurpose modmap applies."""
        key = inkey
        chosen = [r for r in self.active if r.kind == "modmap" and r.when is not None
                  and _holds(r.mappings, inkey)]
        default = [r for r in self.rules if r.kind == "modmap" and r.when is None]
        for r in chosen[:1] or default:
            if _holds(r.mappings, inkey):
                key = int(_get(r.mappings, inkey))
                break
        multi = [r for r in self.active if r.kind == "multipurpose" and r.when is not None
                 and _holds(r.mappings, inkey)]
        multi_default = [r for r in self.rules if r.kind == "multipurpose" and r.when is None]
        for r in multi[:1] or multi_default:
            if _holds(r.mappings, key):
                value = list(_get(r.mappings, key))
                return key, int(value[0]), int(value[1])
        return key, None, None

    def press(self, held, key):
        """The effect of `key` (code) tapped with `held` (codes) down, after
        the modmaps. Held keys that are not modifiers are unsupported."""
        rule, action = self.lookup(frozenset(held), key)
        if rule is not None:
            return self.run_action(rule, action)
        held_names = sorted(self.name(k) for k in held)
        if not set(held_names) <= set(notation.OUTPUT_MOD_OF_KEY):
            return Effect(unsupported="a held key with no output modifier")
        return Effect(tokens=[notation.passthrough_token(held_names, self.name(key))])

    def physical(self, keys):
        """The effect of physical keys (codes): all but the last held in
        order, the last tapped."""
        held = []
        for k in keys[:-1]:
            mapped, _tap, hold = self.modmap(k)
            mapped = hold if hold is not None else mapped
            if self.name(mapped) not in notation.MODIFIER_KEYS:
                return Effect(unsupported=f"{self.name(k)} is not a modifier after the modmaps")
            held.append(mapped)
        mapped, tap, _hold = self.modmap(keys[-1])
        last = tap if tap is not None else mapped
        if not held and self.name(last) in notation.MODIFIER_KEYS:
            rule, action = self.lookup(frozenset(), last)
            if rule is not None:
                return self.run_action(rule, action)
            return Effect(tokens=[self.name(last)])
        return self.press(held, last)


def _stores_globals(fn):
    code = getattr(fn, "__code__", None)
    return code is not None and any(i.opname == "STORE_GLOBAL" for i in dis.get_instructions(code))


def _holds(mappings, key):
    return any(int(k) == int(key) for k in mappings if is_key(k))


def _get(mappings, key):
    for k, v in mappings.items():
        if is_key(k) and int(k) == int(key):
            return v
    raise KeyError(key)
