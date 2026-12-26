"""The engine's lookup rules, on hand-built rules."""

import unittest

from parity.toshy import api as A
from parity.toshy import simulate as S
from parity.toshy.actions import Effect

from . import test_stubs_api

NAMES = {1: "ESC", 29: "LEFTCTRL", 30: "A", 36: "J", 42: "LEFTSHIFT", 56: "LEFTALT", 58: "CAPSLOCK",
         97: "RIGHTCTRL", 100: "RIGHTALT", 125: "LEFTMETA", 126: "RIGHTMETA", 20: "T", 28: "ENTER"}


class Engine(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fx = test_stubs_api.Api
        cls.fx.setUpClass()
        cls.K = cls.fx.key.Key

    @classmethod
    def tearDownClass(cls):
        cls.fx.tearDownClass()

    def engine(self, rules, g=None):
        for i, r in enumerate(rules):
            r.index = i
            if r.kind == "keymap":
                r.table = self.fx.api.expand(r.mappings)
        e = S.Engine(g if g is not None else {}, rules, NAMES)
        e.prepare(S.Ctx(device_name="cabbie-test apple keyboard", wm_class="app", wm_name=""), "apple")
        return e

    def test_first_active_conditional_modmap_wins_then_the_default(self):
        K = self.K
        rules = [A.Rule("modmap", "default", {K.CAPSLOCK: K.ESC}, None),
                 A.Rule("modmap", "off", {K.CAPSLOCK: K.LEFT_CTRL}, lambda c: False),
                 A.Rule("modmap", "on", {K.CAPSLOCK: K.RIGHT_CTRL}, lambda c: True),
                 A.Rule("modmap", "later", {K.CAPSLOCK: K.LEFT_ALT}, lambda c: True)]
        self.assertEqual(self.engine(rules).modmap(K.CAPSLOCK), (int(K.RIGHT_CTRL), None, None))
        self.assertEqual(self.engine(rules[:2]).modmap(K.CAPSLOCK), (int(K.ESC), None, None))
        self.assertEqual(self.engine(rules[:2]).modmap(K.A), (int(K.A), None, None))

    def test_multipurpose_applies_to_the_key_after_the_modmap(self):
        K = self.K
        rules = [A.Rule("modmap", "m", {K.LEFT_META: K.CAPSLOCK}, lambda c: True),
                 A.Rule("multipurpose", "mp", {K.CAPSLOCK: [K.ESC, K.RIGHT_CTRL]}, None)]
        e = self.engine(rules)
        self.assertEqual(e.modmap(K.LEFT_META), (int(K.CAPSLOCK), int(K.ESC), int(K.RIGHT_CTRL)))
        self.assertEqual(e.physical([int(K.LEFT_META)]).tokens, ["ESC"])
        self.assertEqual(e.physical([int(K.LEFT_META), int(K.J)]).tokens, ["Ctrl-J"])

    def test_first_active_keymap_with_the_exact_keys_wins(self):
        C = self.fx.m.C
        rules = [A.Rule("keymap", "inactive", {C("RC-t"): C("C-a")}, lambda c: False),
                 A.Rule("keymap", "first", {C("RC-t"): C("C-t")}, lambda c: True),
                 A.Rule("keymap", "second", {C("RC-t"): C("C-x"), C("RC-Shift-t"): C("C-Shift-t")}, None)]
        e = self.engine(rules)
        K = self.K
        self.assertEqual(e.press({int(K.RIGHT_CTRL)}, int(K.T)).rule_name, "first")
        eff = e.press({int(K.RIGHT_CTRL), int(K.LEFT_SHIFT)}, int(K.T))
        self.assertEqual((eff.tokens, eff.rule_name), (["Ctrl-Shift-T"], "second"))
        passthrough = e.press({int(K.LEFT_CTRL)}, int(K.T))
        self.assertEqual((passthrough.tokens, passthrough.rule), (["Ctrl-T"], None))

    def test_a_condition_that_raises_is_inactive_and_recorded(self):
        def broken(ctx):
            raise LookupError("no such app list")
        e = self.engine([A.Rule("keymap", "broken", {}, broken)])
        self.assertEqual(e.active, [])
        self.assertIn("LookupError", e.errors[0])

    def test_state_written_by_an_action_is_put_back(self):
        g = {"flag": False}

        def flip():
            g["flag"] = True
        C = self.fx.m.C
        e = self.engine([A.Rule("keymap", "k", {C("RC-a"): flip}, None)], g)
        eff = e.press({int(self.K.RIGHT_CTRL)}, int(self.K.A))
        self.assertTrue(eff.state_changed)
        self.assertFalse(g["flag"])

    def test_unsupported_actions(self):
        C = self.fx.m.C
        rules = [A.Rule("keymap", "k", {C("RC-a"): {C("b"): C("c")}, C("RC-t"): lambda: 1 / 0,
                                        C("RC-j"): object()}, None)]
        e = self.engine(rules)
        K = self.K
        self.assertEqual(e.press({int(K.RIGHT_CTRL)}, int(K.A)).unsupported, "a nested keymap")
        self.assertIn("ZeroDivisionError", e.press({int(K.RIGHT_CTRL)}, int(K.T)).unsupported)
        self.assertIn("object", e.press({int(K.RIGHT_CTRL)}, int(K.J)).unsupported)

    def test_callables_with_and_without_the_context(self):
        C = self.fx.m.C
        rules = [A.Rule("keymap", "k", {C("RC-a"): lambda ctx: C("C-a") if ctx.wm_class == "app" else None,
                                        C("RC-t"): lambda: [C("C-t"), A.Sleep(5)]}, None)]
        e = self.engine(rules)
        K = self.K
        self.assertEqual(e.press({int(K.RIGHT_CTRL)}, int(K.A)).tokens, ["Ctrl-A"])
        self.assertEqual(e.press({int(K.RIGHT_CTRL)}, int(K.T)).tokens, ["Ctrl-T", "sleep(5)"])

    def test_held_keys_that_are_not_modifiers(self):
        K = self.K
        rules = [A.Rule("modmap", "m", {K.LEFT_META: K.A}, None)]
        e = self.engine(rules)
        self.assertIn("not a modifier", e.physical([int(K.LEFT_META), int(K.J)]).unsupported)

    def test_effect_json(self):
        self.assertEqual(sorted(Effect(tokens=["A"]).as_json()),
                         ["bind", "origins", "rule", "rule_name", "state_changed", "tokens", "unsupported"])


if __name__ == "__main__":
    unittest.main()
