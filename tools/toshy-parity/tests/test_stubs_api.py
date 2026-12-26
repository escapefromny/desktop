import ast
import importlib.util
import os
import sys
import tempfile
import unittest

from parity.toshy import api as A
from parity.toshy import stubs
from parity.toshy.simulate import Ctx

from . import fixture

SOURCE = '''
from other import SHARED, MISSING
BASE = 4
FLAGS = 1 << 3
MIXED = BASE | FLAGS
NEG = -BASE
NAMES = ["a", "b"]
ALIAS = SHARED
NOT_LITERAL = compute()


class Flag:
    ONE = 1 << 0
    TWO = ONE << 1
    BOTH = ONE | TWO


class Prefs:
    LIMIT = 3

    def __init__(self, path):
        self.enabled = True
        self.mode = SHARED
        self.count = BASE + 1
        self._hidden = 1
        self.path = path
        if path:
            self.enabled = False

    def method(self):
        return 1


def helper():
    return 1
'''


class Model(unittest.TestCase):
    def setUp(self):
        other = stubs.SourceModel(ast.parse("SHARED = 'shared'"), lambda n: None)
        self.model = stubs.SourceModel(ast.parse(SOURCE), lambda n: other if n == "other" else None)

    def test_constants(self):
        c = self.model.constants
        self.assertEqual((c["BASE"], c["FLAGS"], c["MIXED"], c["NEG"]), (4, 8, 12, -4))
        self.assertEqual(c["NAMES"], ["a", "b"])
        self.assertEqual((c["SHARED"], c["ALIAS"]), ("shared", "shared"))
        self.assertNotIn("MISSING", c)
        self.assertNotIn("NOT_LITERAL", c)

    def test_class_defaults(self):
        Prefs = self.model.make_class("Prefs")
        p = Prefs("/x")
        self.assertEqual((p.enabled, p.mode, p.count, Prefs.LIMIT), (True, "shared", 5, 3))
        self.assertFalse(hasattr(type(p), "_hidden") or "_hidden" in vars(p))
        self.assertIsInstance(p.path, stubs.Inert)
        self.assertIsInstance(p.method(), stubs.Inert)
        self.assertIn(p, stubs.INSTANCES)

    def test_overrides(self):
        Prefs = self.model.make_class("Prefs")
        Prefs.OVERRIDES["enabled"] = False
        self.assertFalse(Prefs(None).enabled)

    def test_enum_like_classes(self):
        Flag = self.model.make_class("Flag")
        self.assertEqual((Flag.ONE, Flag.TWO, Flag.BOTH), (1, 2, 3))

    def test_functions(self):
        self.assertIn("helper", self.model.functions)


class InertObject(unittest.TestCase):
    def test_absorbs_everything(self):
        x = stubs.Inert()
        self.assertFalse(x)
        self.assertFalse(x.a.b())
        self.assertEqual((str(x), f"{x}", len(x), list(x), int(x)), ("", "", 0, [], 0))
        self.assertFalse(3 in x)
        self.assertFalse(x < 1 or x > 1)
        self.assertIs(x & 4, x)
        self.assertIs(4 | x, x)
        with x as y:
            self.assertIs(y, x)
        self.assertNotEqual(x, stubs.Inert())

    def test_get_answers_from_the_overrides(self):
        stubs.ENV_OVERRIDES["DESKTOP_ENV"] = "exampledesk"
        try:
            x = stubs.Inert()
            self.assertEqual(x.get("DESKTOP_ENV", "none"), "exampledesk")
            self.assertEqual(x.get("DISTRO_ID", "none"), "none")
            self.assertEqual(x["DESKTOP_ENV"], "exampledesk")
        finally:
            stubs.ENV_OVERRIDES.clear()

    def test_stand_in_module(self):
        m = stubs.StandIn("pkg.mod", None)
        self.assertIsInstance(m.anything, stubs.Inert)
        self.assertIs(m.anything, m.anything)
        with self.assertRaises(AttributeError):
            m.__wrapped__


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


class Api(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory()
        fixture.write(cls.dir.name, os.path.join(cls.dir.name, "x"))
        models = os.path.join(cls.dir.name, "km", "models")
        load_module("fx", os.path.join(cls.dir.name, "km", "__init__.py"))
        load_module("fx.models", os.path.join(models, "__init__.py"))
        cls.key = load_module("fx.models.key", os.path.join(models, "key.py"))
        cls.mod = load_module("fx.models.modifier", os.path.join(models, "modifier.py"))
        with open(os.path.join(cls.dir.name, "km", "api.py")) as f:
            cls.api = A.Api(f.read(), cls.key, cls.mod)
        cls.m = cls.api.build()

    @classmethod
    def tearDownClass(cls):
        cls.dir.cleanup()

    def test_combo_parsing(self):
        c = self.m.C("RC-Shift-t")
        self.assertEqual([m.aliases[0] for m in c.modifiers], ["RC", "Shift"])
        self.assertEqual(c.key, self.key.Key.T)
        self.assertEqual(self.m.C("Shift-RC-t"), c)
        self.assertEqual(self.m.C("Ctrl-c").modifiers[0].aliases[0], "C")
        with self.assertRaises(KeyError):
            self.m.C("RC-nosuchkey")

    def test_hints_come_from_the_api_source(self):
        self.assertEqual(self.m.bind, A.Hint("BIND"))
        self.assertEqual(self.m.swallow, A.Hint("IGNORE"))
        self.assertEqual(self.m.ComboHint.IGNORE, A.Hint("IGNORE"))

    def test_other_public_names_are_inert(self):
        self.assertIsInstance(self.m.timeouts(multipurpose=1), stubs.Inert)
        self.assertIn("timeouts", self.m.__all__)

    def test_expansion_tries_both_sides(self):
        K = self.key.Key
        table = self.api.expand({self.m.C("C-a"): "either", self.m.C("RC-b"): "right"})
        self.assertEqual(table[(frozenset({K.LEFT_CTRL}), K.A)][0], "either")
        self.assertEqual(table[(frozenset({K.RIGHT_CTRL}), K.A)][0], "either")
        self.assertEqual(table[(frozenset({K.RIGHT_CTRL}), K.B)][0], "right")
        self.assertNotIn((frozenset({K.LEFT_CTRL}), K.B), table)

    def test_an_expanded_entry_replaces_a_one_sided_one(self):
        K = self.key.Key
        table = self.api.expand({self.m.C("C-a"): "either", self.m.C("RC-a"): "right"})
        self.assertEqual(table[(frozenset({K.RIGHT_CTRL}), K.A)][0], "either")

    def test_actions(self):
        self.assertEqual(self.m.sleep(0.1), A.Sleep(100))
        self.assertEqual(self.m.str_to_keystrokes("x"), A.Text("x"))
        self.assertEqual(self.m.unicode_addr_to_keystrokes(0xE9), A.Unicode("é"))
        self.assertEqual(self.m.MultiTap("a", None, tap3="c").levels, {1: "a", 3: "c"})

    def test_level3_key_list_is_read_from_the_source(self):
        before = len(self.api.rules)
        self.m.setup_level3_combos_via_left_alt()
        rule = self.api.rules[before]
        self.assertTrue(rule.generated)
        self.assertEqual(len(rule.mappings), 4)


class ContextMatcher(unittest.TestCase):
    def ctx(self, cls="Viewer", name="Main", dev="kbd", numlock=False):
        return Ctx(device_name=dev, wm_class=cls, wm_name=name, numlock_on=numlock)

    def test_class_name_and_device(self):
        m = A.match_props(clas="^viewer$", name="^Main$")
        self.assertTrue(m(self.ctx()))
        self.assertFalse(m(self.ctx(name="Other")))
        self.assertTrue(A.match_props(devn="kb")(self.ctx()))

    def test_case_sensitivity(self):
        self.assertFalse(A.match_props(clas="^viewer$", cse=True)(self.ctx()))

    def test_negation_and_locks(self):
        self.assertFalse(A.match_props(not_clas="^viewer$")(self.ctx()))
        self.assertTrue(A.match_props(not_name="^Dlg$")(self.ctx()))
        self.assertTrue(A.match_props(numlk=True)(self.ctx(numlock=True)))
        self.assertFalse(A.match_props(numlk=True)(self.ctx()))

    def test_lists(self):
        m = A.match_props(lst=[{"clas": "^a$"}, {"clas": "^viewer$"}])
        self.assertTrue(m(self.ctx()))
        self.assertFalse(A.match_props(not_lst=[{"clas": "^viewer$"}])(self.ctx()))

    def test_empty_values(self):
        self.assertFalse(A.match_props(clas="^viewer$")(Ctx(device_name=None, wm_class=None, wm_name=None)))

    def test_calls_are_recorded(self):
        A.match_props(clas="^recorded$")
        self.assertIn({"clas": "^recorded$"}, A.MatchRecord.calls)


if __name__ == "__main__":
    unittest.main()
