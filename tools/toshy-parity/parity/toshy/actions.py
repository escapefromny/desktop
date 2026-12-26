"""Following a reference action to the output tokens it produces."""

import inspect
from dataclasses import dataclass, field

from .. import notation
from . import api as A


class Unsupported(Exception):
    pass


@dataclass
class Effect:
    tokens: list = field(default_factory=list)
    bind: bool = False
    rule: object = None             # rule index, None for passthrough
    rule_name: object = None
    origins: list = field(default_factory=list)    # qualified names of callables run
    taps: object = None             # tap count -> Effect, for multitap actions
    state_changed: bool = False
    unsupported: object = None      # reason, when the action cannot be followed

    def as_json(self):
        return {"tokens": self.tokens, "bind": self.bind, "rule": self.rule,
                "rule_name": self.rule_name, "origins": self.origins,
                "state_changed": self.state_changed, "unsupported": self.unsupported}


class Actions:
    """Action handling for simulate.Engine, which provides `name`, `ctx`
    and `restore`."""

    def effect(self, action, eff, depth=0):
        if depth > 8:
            raise Unsupported("actions nest too deeply")
        if action is None:
            return
        if isinstance(action, A.Hint):
            if action.name == "BIND":
                eff.bind = True
            elif action.name != "IGNORE":
                raise Unsupported(f"combo hint {action.name}")
            return
        if isinstance(action, A.Combo):
            mods = set()
            for m in action.modifiers:
                out = notation.OUTPUT_MOD_OF_KEY.get(self.name(m.keys[0]))
                if out is None:
                    raise Unsupported(f"output modifier {m}")
                mods.add(out)
            eff.tokens.append(notation.chord_token(mods, self.name(action.key)))
        elif isinstance(action, (list, tuple)):
            for a in action:
                self.effect(a, eff, depth + 1)
        elif isinstance(action, A.Sleep):
            eff.tokens.append(f"sleep({action.ms})")
        elif isinstance(action, A.Text):
            eff.tokens.extend(notation.text_tokens(action.text))
        elif isinstance(action, A.Unicode):
            eff.tokens.extend(notation.unicode_tokens(action.text))
        elif isinstance(action, A.Taps):
            raise Unsupported("a multitap action inside another action")
        elif isinstance(action, dict):
            raise Unsupported("a nested keymap")
        elif is_key(action):
            eff.tokens.append(self.name(action))
        elif callable(action):
            eff.origins.append(getattr(action, "__qualname__", type(action).__name__))
            try:
                takes_ctx = _takes_argument(action)
                result = action(self.ctx) if takes_ctx else action()
            except Unsupported:
                raise
            except Exception as e:
                raise Unsupported(f"action raised {type(e).__name__}: {e}") from None
            self.effect(result, eff, depth + 1)
        else:
            raise Unsupported(f"action of type {type(action).__name__}")

    def run_action(self, rule, action):
        eff = Effect(rule=rule.index, rule_name=rule.name)
        if isinstance(action, A.Taps):
            eff.taps = {}
            for n, a in sorted(action.levels.items()):
                eff.taps[n] = self.run_action(rule, a)
            return eff
        try:
            self.effect(action, eff)
        except Unsupported as e:
            eff.unsupported = str(e)
        eff.state_changed = self.restore()
        return eff

    def press_keep(self, held, key):
        """Runs the action for `key` with `held` down and keeps whatever
        state it leaves (the first step of a sequence)."""
        rule, action = self.lookup(frozenset(held), key)
        if rule is not None and not isinstance(action, A.Taps):
            try:
                self.effect(action, Effect())
            except Unsupported:
                pass



def is_key(x):
    return isinstance(x, int) and not isinstance(x, bool) and type(x).__name__ == "Key"


def _takes_argument(fn):
    try:
        params = inspect.signature(fn).parameters.values()
    except (TypeError, ValueError):
        return False
    return any(p.kind in (p.POSITIONAL_ONLY, p.POSITIONAL_OR_KEYWORD, p.VAR_POSITIONAL)
               for p in params)
