"""Tests for the app group rule sets (group_rules.py). Run:
python3 -I -B -m unittest discover -s tools/inventory-tests
"""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import generate  # noqa: E402
import group_rules  # noqa: E402
from cases import CaseError  # noqa: E402


class SplitTop(unittest.TestCase):
    def test_top_level_alternatives(self):
        self.assertEqual(group_rules.split_top("a|b|c"), ["a", "b", "c"])
        self.assertEqual(group_rules.split_top("a"), ["a"])
        self.assertEqual(group_rules.split_top(""), [""])
        self.assertEqual(group_rules.split_top("a|"), ["a", ""])

    def test_nested_escaped_and_classed_bars_stay(self):
        self.assertEqual(group_rules.split_top("(a|b)c|d"), ["(a|b)c", "d"])
        self.assertEqual(group_rules.split_top("a\\|b|c"), ["a\\|b", "c"])
        self.assertEqual(group_rules.split_top("[|]x|y"), ["[|]x", "y"])
        self.assertEqual(group_rules.split_top("[]|]x|y"), ["[]|]x", "y"])
        self.assertEqual(group_rules.split_top("[^]|]x|y"), ["[^]|]x", "y"])
        self.assertEqual(group_rules.split_top("[(]|y"), ["[(]", "y"])

    def test_unbalanced_patterns_are_errors(self):
        for bad in ("(a|b", "a)|b", "[a|b"):
            with self.subTest(pattern=bad), self.assertRaises(CaseError):
                group_rules.split_top(bad)


class TitleRules(unittest.TestCase):
    def test_a_title_rule_splits_its_pattern(self):
        self.assertEqual(
            group_rules.rules_of({"title": "compose:.*|write:.*"}, "title"),
            [("", "", "compose:.*", ""), ("", "", "write:.*", "")],
        )
        self.assertEqual(group_rules.rules_of({"title": "(a|b):.*"}, "title"), [("", "", "(a|b):.*", "")])

    def test_a_bare_pattern_in_a_title_group_is_a_title(self):
        # groups.md's backtick lists hold bare patterns; in a title group
        # they are titles, not apps.
        self.assertEqual(group_rules.rules_of("write:.*", "title"), [("", "", "write:.*", "")])

    def test_a_title_rule_with_any_other_field_is_an_error(self):
        for bad in ({"app": "x"}, {"title": "t", "app": "x"}, {"title": "t", "not_title": "n"}, {}):
            with self.subTest(rule=bad), self.assertRaises(CaseError):
                group_rules.rules_of(bad, "title")

    def test_a_merged_title_alternation_equals_its_two_rules(self):
        merged = {"t": {"kind": "title", "rules": [{"title": "a|b"}]}}
        two = {"t": {"kind": "title", "rules": [{"title": "b"}, {"title": "a"}]}}
        self.assertEqual(group_rules.group_rules(merged), group_rules.group_rules(two))

    def test_an_added_title_changes_the_set(self):
        # The mutant inventory_groups.rs must catch, from the Python side.
        base = {"t": {"kind": "title", "rules": [{"title": "compose:.*"}, {"title": "write:.*"}]}}
        more = {"t": {"kind": "title", "rules": base["t"]["rules"] + [{"title": "re:.*"}]}}
        self.assertNotEqual(group_rules.group_rules(base), group_rules.group_rules(more))


class Rules(unittest.TestCase):
    def test_a_rule_splits_its_app_and_keeps_its_other_fields(self):
        rule = {"app": "org.remmina.remmina|remmina", "not_title": "main"}
        self.assertEqual(
            group_rules.rules_of(rule),
            [("org.remmina.remmina", "", "", "main"), ("remmina", "", "", "main")],
        )
        self.assertEqual(group_rules.rules_of("a|b"), [("a", "", "", ""), ("b", "", "", "")])
        self.assertEqual(group_rules.rules_of({"app": "x", "title": "p|q"}), [("x", "", "p|q", "")])
        self.assertEqual(group_rules.rules_of({"title": "t"}), [("", "", "t", "")])

    def test_an_unknown_field_is_an_error(self):
        with self.assertRaises(CaseError):
            group_rules.rules_of({"app": "x", "class": "y"})

    def test_a_merged_alternation_equals_its_two_rules(self):
        merged = {"g": {"kind": "app", "rules": [{"app": "a|b", "not_title": "t"}]}}
        two = {"g": {"kind": "app", "rules": [{"app": "b", "not_title": "t"}, {"app": "a", "not_title": "t"}]}}
        self.assertEqual(group_rules.group_rules(merged), group_rules.group_rules(two))

    def test_app_and_title_groups_sorted_by_name_and_rule(self):
        groups = {
            "z": {"kind": "app", "rules": ["b", "a"]},
            "t": {"kind": "title", "rules": [{"title": "y"}, {"title": "x"}]},
            "a": {"kind": "app", "rules": ["c"]},
        }
        got = group_rules.group_rules(groups)
        self.assertEqual(list(got), ["a", "t", "z"])
        self.assertEqual(got["z"], [("a", "", "", ""), ("b", "", "", "")])
        self.assertEqual(got["t"], [("", "", "x", ""), ("", "", "y", "")])

    def test_an_unknown_group_kind_is_an_error(self):
        with self.assertRaises(CaseError):
            group_rules.group_rules({"g": {"kind": "device", "rules": ["x"]}})

    def test_lines_name_each_present_field_and_escape_patterns(self):
        groups = {
            "g": {"kind": "app", "rules": [{"app": "x", "not_app": "y", "title": "té\tz", "not_title": "n\\d"}]},
            "h": {"kind": "app", "rules": ["a|b"]},
            "t": {"kind": "title", "rules": [{"title": "w\u00e9:.*|c:.*"}]},
        }
        self.assertEqual(
            group_rules.lines(groups, generate.escape),
            [
                "g\tapp=x\tnot_app=y\ttitle=t\\u{e9}\\u{9}z\tnot_title=n\\\\d",
                "h\tapp=a",
                "h\tapp=b",
                "t\ttitle=c:.*",
                "t\ttitle=w\\u{e9}:.*",
            ],
        )


if __name__ == "__main__":
    unittest.main()
