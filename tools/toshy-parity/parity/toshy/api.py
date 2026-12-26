"""A stand-in for the keymapper's config API that records the rules a
config defines instead of installing them.

The names offered are the public ones of the real API module, read from
its source at run time. The ones that shape rules (combos, keymaps,
modmaps, context matching, and the action helpers) are implemented here;
every other public name is an inert function.
"""

import ast
import importlib
import itertools
import re
import types
from dataclasses import dataclass, field

from . import stubs


@dataclass
class Rule:
    kind: str                   # keymap, modmap or multipurpose
    name: str
    mappings: dict
    when: object                # None or a callable taking the context
    generated: bool = False     # made by a helper rather than written out
    index: int = 0
    table: dict = field(default_factory=dict)   # keymaps: (mods, key) -> (action, written)


@dataclass(frozen=True)
class Hint:
    name: str                   # BIND, IGNORE, ...


@dataclass(frozen=True)
class Sleep:
    ms: int


@dataclass(frozen=True)
class Text:
    text: str


@dataclass(frozen=True)
class Unicode:
    text: str


@dataclass
class Taps:
    levels: dict                # tap count -> action


class Combo:
    def __init__(self, modifiers, key):
        self.modifiers = tuple(modifiers)
        self.key = key

    def __eq__(self, other):
        return isinstance(other, Combo) and set(self.modifiers) == set(other.modifiers) \
            and self.key == other.key

    def __hash__(self):
        return hash((frozenset(self.modifiers), self.key))

    def __repr__(self):
        return "-".join([str(m) for m in self.modifiers] + [self.key.name])


class MatchRecord:
    """Every context-matching call the config made, in order."""
    calls = []


# Context property each string matcher reads, by the API's parameter name.
_MATCH_FIELDS = {"clas": "wm_class", "name": "wm_name", "devn": "device_name"}
_MATCH_FLAGS = {"numlk": "numlock_on", "capslk": "capslock_on"}


def match_props(**kwargs):
    """The API's context matcher: anchored-or-not regular expressions on the
    window class, window name and device name (case-insensitive unless
    asked), optionally negated, lock-key states, and lists of the same."""
    MatchRecord.calls.append(dict(kwargs))
    flags = 0 if kwargs.get("cse") else re.I
    tests = []
    for param, prop in _MATCH_FIELDS.items():
        for negate in (False, True):
            pattern = kwargs.get(("not_" if negate else "") + param)
            if pattern is not None:
                rx = re.compile(pattern, flags)
                tests.append((prop, rx, negate))
    lock_tests = [(prop, kwargs[p]) for p, prop in _MATCH_FLAGS.items() if kwargs.get(p) is not None]
    any_of = [match_props(**d) for d in kwargs.get("lst") or ()]
    none_of = [match_props(**d) for d in kwargs.get("not_lst") or ()]

    def matcher(ctx):
        for prop, want in lock_tests:
            if bool(getattr(ctx, prop)) is not bool(want):
                return False
        for prop, rx, negate in tests:
            if bool(rx.search(getattr(ctx, prop) or "")) == negate:
                return False
        if any_of and not any(m(ctx) for m in any_of):
            return False
        if none_of and any(m(ctx) for m in none_of):
            return False
        return True
    return matcher


class Api:
    """Builds the stand-in module. `source` is the real API module's text."""

    def __init__(self, source, key_module, modifier_module):
        self.tree = ast.parse(source)
        self.Key = key_module.Key
        self.Modifier = modifier_module.Modifier
        self.rules = []
        self.module = types.ModuleType("config_api_stand_in")

    def _public_names(self):
        names = {}
        for node in self.tree.body:
            if isinstance(node, (ast.FunctionDef, ast.ClassDef)):
                names[node.name] = node
            elif isinstance(node, ast.Assign):
                for t in node.targets:
                    if isinstance(t, ast.Name):
                        names[t.id] = node
            elif isinstance(node, ast.Import):
                for a in node.names:
                    names[(a.asname or a.name).split(".")[0]] = node
        return {k: v for k, v in names.items() if not k.startswith("_")}

    def _hint_aliases(self):
        """Module names bound to a combo hint (`x = SomeHint.NAME`)."""
        out = {}
        for node in self.tree.body:
            if isinstance(node, ast.Assign) and isinstance(node.value, ast.Attribute) \
                    and node.value.attr.isupper():
                for t in node.targets:
                    if isinstance(t, ast.Name):
                        out[t.id] = Hint(node.value.attr)
        return out

    def _constant_loop_list(self, function_name):
        """The literal list a helper function loops over, resolved from the
        API module's own constants; None when it is not one."""
        consts = stubs.SourceModel(self.tree, lambda name: None).constants
        for node in self.tree.body:
            if isinstance(node, ast.FunctionDef) and node.name == function_name:
                for sub in ast.walk(node):
                    if isinstance(sub, ast.For) and isinstance(sub.iter, ast.Name):
                        value = consts.get(sub.iter.id)
                        if isinstance(value, (list, tuple)):
                            return list(value)
        return None

    def combo(self, expression):
        mods = []
        rest = expression
        aliases = sorted(self.Modifier.all_aliases(), key=len, reverse=True)
        while True:
            for alias in aliases:
                if rest.startswith(alias + "-") and len(rest) > len(alias) + 1:
                    mod = self.Modifier.from_alias(alias)
                    if mod not in mods:
                        mods.append(mod)
                    rest = rest[len(alias) + 1:]
                    break
            else:
                break
        return Combo(mods, self.Key[rest.upper()])

    def _record(self, kind, name, mappings, when, generated=False):
        rule = Rule(kind, name, mappings, when, generated, index=len(self.rules))
        if kind == "keymap":
            rule.table = self.expand(mappings)
        self.rules.append(rule)
        return rule

    def expand(self, mappings):
        """(frozenset of held key codes, key code) -> (action, combo as
        written), with each either-side modifier tried on both sides. An
        expanded entry replaces a one-sided entry for the same keys, as the
        keymapper does."""
        plain, expanded = {}, {}
        for combo, action in mappings.items():
            if not isinstance(combo, Combo):
                continue
            choices = [list(m.keys) for m in combo.modifiers]
            target = plain if all(len(c) == 1 for c in choices) else expanded
            for pick in itertools.product(*choices):
                target[(frozenset(int(k) for k in pick), int(combo.key))] = (action, repr(combo))
        plain.update(expanded)
        return plain

    def build(self):
        m = self.module
        api = self
        for name, node in self._public_names().items():
            if isinstance(node, ast.Import):
                try:
                    setattr(m, name, importlib.import_module(name))
                except ImportError:
                    setattr(m, name, stubs.Inert())
            else:
                setattr(m, name, stubs._inert_function(name))
        for name, hint in self._hint_aliases().items():
            setattr(m, name, hint)
        m.ComboHint = types.SimpleNamespace(**{h.name: h for h in self._hint_aliases().values()})
        m.Key, m.Modifier, m.Combo = self.Key, self.Modifier, Combo
        m.combo = m.C = m.K = self.combo
        m.matchProps = match_props
        m.keymap = lambda name, mappings, when=None: api._record("keymap", name, mappings, when)
        m.modmap = lambda name, mappings, when=None: api._record("modmap", name, mappings, when)
        m.multipurpose_modmap = lambda name, mappings, when=None: api._record(
            "multipurpose", name, mappings, when)
        m.sleep = lambda sec: Sleep(round(sec * 1000))
        m.str_to_keystrokes = Text
        m.unicode_addr_to_keystrokes = lambda cp: Unicode(chr(cp))
        m.unicode_str_to_keystrokes = Unicode
        m.MultiTap = self.taps
        m.setup_level3_combos_via_left_alt = self.level3
        m.__all__ = [n for n in dir(m) if not n.startswith("_")]
        return m

    @staticmethod
    def taps(*args, **kwargs):
        """Actions by tap count: positional ones from one tap up, keyword ones
        by the count in their name."""
        levels = {n: v for n, v in enumerate(args, start=1) if v is not None}
        for k, v in kwargs.items():
            digits = re.search(r"(\d+)", k)
            if digits and v is not None:
                levels[int(digits.group(1))] = v
        return Taps(levels)

    def level3(self, when=None):
        """The helper that makes the left Alt key, held with a character
        key (and optionally Shift), act as the right Alt key, so that Left
        Option reaches the AltGr layers. The keys it covers are read from
        the API source."""
        keys = self._constant_loop_list("setup_level3_combos_via_left_alt")
        if keys is None:
            self._record("keymap", "level-3 helper (key list unreadable)", {}, when, generated=True)
            return
        table = {}
        for k in keys:
            table[self.combo(f"LAlt-{k}")] = self.combo(f"RAlt-{k}")
            table[self.combo(f"Shift-LAlt-{k}")] = self.combo(f"Shift-RAlt-{k}")
        self._record("keymap", "level-3 helper (generated)", table, when or (lambda ctx: True),
                     generated=True)
