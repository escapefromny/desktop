import re
import unittest
from types import SimpleNamespace

from parity import divergences as D
from parity import notation as N
from parity.report import Decision


def gap(**kw):
    base = dict(kind=N.GUI, toshy_rule=None, toshy_rule_name=None, toshy_origin=[],
                cabbie_diagnostic=False, toshy_tokens=["A"], multi_lang=False, multi_lang_quirk=False)
    base.update(kw)
    return SimpleNamespace(**base)


ALL = set(D.IDS)


class Switches(unittest.TestCase):
    def test_everything_on_by_default(self):
        self.assertEqual(D.parse_switches([]), ALL)

    def test_switching_some_off(self):
        self.assertEqual(D.parse_switches(["d1", " G11 "]), ALL - {"D1", "G11"})

    def test_all_off(self):
        self.assertEqual(D.parse_switches(["all"]), set())

    def test_unknown(self):
        with self.assertRaisesRegex(ValueError, "D9"):
            D.parse_switches(["D9"])

    def test_every_category_is_described(self):
        self.assertEqual(len(D.IDS), len(set(D.IDS)))
        self.assertEqual(set(D.IDS), {"D1", "D2", "D3", "D4", "D5", "D6", "G10", "G11"})


class RunModes(unittest.TestCase):
    def test_d1_runs_windows_keyboards_by_position(self):
        self.assertEqual(D.cabbie_kbtype("windows", ALL), ("pc", {"pc_layout": "position"}))

    def test_d1_off_leaves_cabbie_default(self):
        self.assertEqual(D.cabbie_kbtype("windows", ALL - {"D1"}), ("pc", {}))

    def test_other_types_pass_through(self):
        for k in ("apple", "ibm", "chromebook"):
            self.assertEqual(D.cabbie_kbtype(k, ALL), (k, {}))

    def test_d4_turns_option_chars_off(self):
        self.assertEqual(D.run_settings(ALL, {}), {"option_chars": "off"})
        self.assertEqual(D.run_settings(ALL - {"D4"}, {}), {})

    def test_d4_yields_to_the_operator(self):
        self.assertEqual(D.run_settings(ALL, {"option_chars": "abc"}), {})


class Diagnostics(unittest.TestCase):
    def test_slot_decides(self):
        d = Decision("keymap", "/x/keymaps/99-diagnostics.toml:4:1", "Diag", '"A" = "B"')
        self.assertTrue(D.is_diagnostic_decision([d], ["B"]))

    def test_effect_tokens_decide(self):
        self.assertTrue(D.is_diagnostic_decision([], ["builtin(type_context)"]))
        self.assertTrue(D.is_diagnostic_decision([], ['notify("x")']))

    def test_neither(self):
        d = Decision("keymap", "/x/keymaps/30-apps.toml:4:1", "Apps", '"A" = "B"')
        self.assertFalse(D.is_diagnostic_decision([d], ["B", 'exec(["x"])']))
        self.assertFalse(D.is_diagnostic_decision([Decision("defaults", text="A")], ["A"]))

    def test_rules_found_only_outside_remote(self):
        items = [gap(toshy_rule=3, cabbie_diagnostic=True),
                 gap(toshy_rule=4, cabbie_diagnostic=True, kind=N.REMOTE),
                 gap(toshy_rule=5, cabbie_diagnostic=False),
                 gap(toshy_rule=None, cabbie_diagnostic=True),
                 gap(toshy_rule=0, cabbie_diagnostic=True, kind=N.TERMINAL)]
        self.assertEqual(D.diagnostic_rules(items), {0, 3})


class Classify(unittest.TestCase):
    def test_plain_gap_has_no_category(self):
        self.assertEqual(D.classify(gap(), ALL, set(), []), [])

    def test_d3(self):
        g = gap(toshy_origin=["isDoubleTap.<locals>._f"])
        self.assertEqual(D.classify(g, ALL, set(), []), ["D3"])
        self.assertEqual(D.classify(g, ALL - {"D3"}, set(), []), [])

    def test_d6(self):
        g = gap(cabbie_diagnostic=True)
        self.assertEqual(D.classify(g, ALL, set(), []), ["D6"])
        self.assertEqual(D.classify(g, ALL - {"D6"}, set(), []), [])
        self.assertEqual(D.classify(gap(cabbie_diagnostic=True, kind=N.REMOTE), ALL, set(), []), [])

    def test_g10_by_rule_seen_elsewhere(self):
        g = gap(kind=N.REMOTE, toshy_rule=7)
        self.assertEqual(D.classify(g, ALL, {7}, []), ["G10"])
        self.assertEqual(D.classify(g, ALL, {8}, []), [])
        self.assertEqual(D.classify(g, ALL - {"G10"}, {7}, []), [])

    def test_g10_by_operator_pattern(self):
        g = gap(kind=N.REMOTE, toshy_rule=7, toshy_rule_name="Status popups")
        self.assertEqual(D.classify(g, ALL, set(), [re.compile("popup", re.I)]), ["G10"])
        self.assertEqual(D.classify(gap(kind=N.GUI, toshy_rule_name="Status popups"),
                                    ALL, set(), [re.compile("popup", re.I)]), [])

    def test_g11(self):
        self.assertEqual(D.classify(gap(multi_lang=True, multi_lang_quirk=True), ALL, set(), []), ["G11"])
        self.assertEqual(D.classify(gap(multi_lang=True, multi_lang_quirk=False), ALL, set(), []), [])
        self.assertEqual(D.classify(gap(multi_lang=False, multi_lang_quirk=True), ALL, set(), []), [])
        self.assertEqual(D.classify(gap(multi_lang=True, multi_lang_quirk=True),
                                    ALL - {"G11"}, set(), []), [])

    def test_several_categories(self):
        g = gap(cabbie_diagnostic=True, multi_lang=True, multi_lang_quirk=True,
                toshy_origin=["isDoubleTap"])
        self.assertEqual(D.classify(g, ALL, set(), []), ["D3", "D6", "G11"])


if __name__ == "__main__":
    unittest.main()
