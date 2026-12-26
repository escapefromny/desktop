import ast
import re
import unittest

from parity.toshy import contexts as C
from parity.toshy import regex_samples as S


class Samples(unittest.TestCase):
    def test_one_per_alternative(self):
        self.assertEqual(S.samples("^alpha$|^beta$"), ["alpha", "beta"])
        self.assertEqual(S.samples("^(?:one|two|three)$"), ["one", "two", "three"])

    def test_optional_and_repeated_parts(self):
        self.assertEqual(S.samples("^.*editor.*$"), ["editor"])
        self.assertEqual(S.samples("^app-?x$"), ["appx"])
        self.assertEqual(S.samples("^ab+c$"), ["abc"])
        self.assertEqual(S.samples("^a{3}$"), ["aaa"])

    def test_classes_and_lookarounds(self):
        self.assertEqual(S.samples("^[Ww]idget$"), ["Widget"])
        self.assertEqual(S.samples(r"^v\d$"), ["v0"])
        self.assertEqual(S.samples("^tool-(?!.*box).*$"), ["tool-"])

    def test_every_sample_matches_and_none_repeat(self):
        for pattern in ("^Org.Example.App$|^org.example.app$", "^x(a|b)(c|d)$", "q|Q"):
            out = S.samples(pattern)
            self.assertEqual(len({s.casefold() for s in out}), len(out))
            for s in out:
                self.assertTrue(re.search(pattern, s, re.I), (pattern, s))

    def test_case_sensitive_patterns_keep_their_case(self):
        self.assertEqual(S.samples("^Q$|^q$", 0), ["Q", "q"])

    def test_nothing_from_bad_or_empty_patterns(self):
        self.assertEqual(S.samples("(unclosed"), [])
        self.assertEqual(S.samples("^$"), [])
        self.assertEqual(S.samples("^.*$"), [])

    def test_sample_count_is_bounded(self):
        many = "^(" + "|".join(f"n{i}" for i in range(500)) + ")$"
        self.assertLessEqual(len(S.samples(many)), S.MAX_SAMPLES)


class Apps(unittest.TestCase):
    def test_generic_app_first_then_in_config_order(self):
        calls = [{"clas": "^beta$|^alpha$"}, {"not_clas": "^gamma$"}, {"clas": "^ALPHA$"}]
        self.assertEqual(C.apps(calls), [(C.GENERIC_APP, ""), ("beta", ""), ("alpha", "")])

    def test_titles_pair_with_classes(self):
        calls = [{"clas": "^viewer$", "name": "^Settings$|^About$"}]
        self.assertEqual(C.apps(calls), [(C.GENERIC_APP, ""), ("viewer", ""),
                                         ("viewer", "Settings"), ("viewer", "About")])

    def test_lists_of_matchers(self):
        calls = [{"lst": [{"clas": "^one$"}, {"clas": "^two$", "name": "^Dlg$"}]}]
        self.assertEqual(C.apps(calls)[1:], [("one", ""), ("two", ""), ("two", "Dlg")])

    def test_titles_are_capped(self):
        calls = [{"clas": "^v$", "name": "^(aa|bb|cc|dd|ee)$"}]
        self.assertEqual(len(C.apps(calls)), 2 + C.MAX_TITLES)

    def test_non_string_patterns_are_skipped(self):
        self.assertEqual(C.apps([{"clas": None}, {"numlk": True}]), [(C.GENERIC_APP, "")])


SOURCE = """
if DESKTOP_ENV == 'Plasma':
    pass
if DESKTOP_ENV.casefold() in ['lxde', 'tiling']:
    pass
if DISTRO_ID not in ('examplelinux',):
    pass
if DE_MAJ_VER in ['40', 'x']:
    pass
if other == 'ignored':
    pass
"""


class Env(unittest.TestCase):
    def test_values(self):
        v = C.env_values(ast.parse(SOURCE))
        self.assertEqual(v["desktop"], ["lxde", "plasma", "tiling"])
        self.assertEqual(v["distro"], ["examplelinux"])
        self.assertEqual(v["desktop_version"], ["39", "40"])

    def test_nothing_found(self):
        self.assertEqual(C.env_values(ast.parse("x = 1")),
                         {"desktop": [], "distro": [], "desktop_version": []})

    def test_variants(self):
        values = {"desktop": ["a", "b"], "distro": ["d"], "desktop_version": ["5"]}
        self.assertEqual(C.env_variants(values), [
            {}, {"desktop": "a"}, {"desktop": "b"}, {"distro": "d"},
            {"desktop": "a", "desktop_version": "5"}, {"desktop": "b", "desktop_version": "5"}])
        self.assertEqual(C.env_variants({}), [{}])


if __name__ == "__main__":
    unittest.main()
