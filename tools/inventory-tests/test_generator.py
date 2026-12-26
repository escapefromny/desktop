"""Self-tests for the inventory test generator.

    python3 -I -m unittest discover -s tools/inventory-tests

They need no inventory checkout: every input is written here.
"""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import cases  # noqa: E402
import expect  # noqa: E402
import group_cases  # noqa: E402
import inventory  # noqa: E402
import notation  # noqa: E402

STATE = {"enter_rename": True, "deadkey": ""}


def play(text, state=STATE, **kw):
    return expect.play(notation.parse(text), dict(state), **kw)


class Notation(unittest.TestCase):
    def test_chords_and_sequences(self):
        self.assertEqual(notation.parse("Ctrl-Shift-T"), ("chord", ("Ctrl", "Shift"), "T"))
        self.assertEqual(
            notation.parse("[Shift-Home, Backspace]"),
            ("seq", [("chord", ("Shift",), "Home"), ("chord", (), "Backspace")]),
        )

    def test_actions(self):
        self.assertEqual(notation.parse("bind(Alt-Tab)"), ("bind", ("chord", ("Alt",), "Tab")))
        self.assertEqual(notation.parse("ignore"), ("ignore",))
        self.assertEqual(notation.parse("sleep(200)"), ("sleep", 200))
        self.assertEqual(
            notation.parse("latch(enter_rename, on=F2, off=Enter, then=toggle)"),
            ("latch", "enter_rename", ("chord", (), "F2"), ("chord", (), "Enter"), "toggle"),
        )

    def test_unicode_holds_characters_not_code_points(self):
        self.assertEqual(notation.parse("unicode(U+00B4)"), ("unicode", "´"))
        self.assertEqual(notation.parse('set(deadkey="U+00B4")'), ("set", "deadkey", "´"))

    def test_modmap_targets(self):
        self.assertEqual(notation.parse_target("role(Cmd)"), ("role", "Cmd"))
        self.assertEqual(
            notation.parse_target("multipurpose(tap=Esc, hold=raw(LEFTCTRL))"),
            ("multipurpose", "Esc", ("raw", "LEFTCTRL")),
        )
        with self.assertRaises(notation.NotationError):
            notation.parse_target("Cmd")


class Expectations(unittest.TestCase):
    def test_sequence_tokens(self):
        self.assertEqual(play("[Shift-Home, Backspace]")[0], ["Shift-HOME", "BACKSPACE"])
        self.assertEqual(play("[F10, sleep(200), S]")[0], ["F10", "sleep(200)", "S"])
        self.assertEqual(play("ignore")[0], [])

    def test_unicode_is_typed_as_ctrl_shift_u_and_hex(self):
        toks, state = play('[unicode(U+00B4), Shift-Left, set(deadkey="U+00B4")]')
        self.assertEqual(toks, ["Ctrl-Shift-U", "B", "4", "SPACE", "Shift-LEFT"])
        self.assertEqual(state["deadkey"], "´")

    def test_latch_reads_and_writes_its_variable(self):
        latch = "latch(enter_rename, on=F2, off=Enter, then=toggle)"
        toks, state = play(latch)
        self.assertEqual((toks, state["enter_rename"]), (["F2"], False))
        toks, state = play(latch, state)
        self.assertEqual((toks, state["enter_rename"]), (["ENTER"], True))

    def test_set_then_bind(self):
        toks, state = play("[set(enter_rename=true), bind(Alt-Tab)]", {"enter_rename": False, "deadkey": ""})
        self.assertEqual((toks, state["enter_rename"]), (["Alt-TAB"], True))


class Groups(unittest.TestCase):
    def test_lookaround_pair(self):
        rule = {"app": "jetbrains-.*", "not_app": "jetbrains-.*toolbox.*"}
        self.assertTrue(group_cases.rule_matches(rule, "jetbrains-idea", ""))
        self.assertFalse(group_cases.rule_matches(rule, "jetbrains-toolbox", ""))

    def test_title_exclusion(self):
        rule = {"app": "remmina", "not_title": "remmina remote desktop client"}
        self.assertTrue(group_cases.rule_matches(rule, "Remmina", "server"))
        self.assertFalse(group_cases.rule_matches(rule, "Remmina", "Remmina Remote Desktop Client"))

    def test_samples_match_their_pattern(self):
        self.assertEqual(group_cases.sample(".*ptyxis.*"), "xptyxisx")
        self.assertEqual(group_cases.sample("konsole|org.kde.konsole"), "konsole")
        with self.assertRaises(cases.CaseError):
            group_cases.sample("a+b")

    def test_group_cases_list_every_group_a_window_is_in(self):
        groups = {
            "browsers": {"kind": "app", "rules": ["firefox", "discord"]},
            "firefoxes": {"kind": "app", "rules": ["firefox"]},
            "titles": {"kind": "title", "rules": ["write:.*"]},
        }
        got = {c["id"]: c["steps"][0][1] for c in group_cases.group_cases(groups)}
        self.assertEqual(
            got,
            {
                "groups.browsers/1": ["browsers", "firefoxes"],
                "groups.browsers/2": ["browsers"],
                "groups.firefoxes/1": ["browsers", "firefoxes"],
            },
        )


    # R-FX2-2: every exclusion is tested with a window it takes out.
    def test_each_exclusion_gets_a_window_it_takes_out(self):
        groups = {
            "dialogs": {"kind": "app", "rules": [{"app": "totem", "not_title": "videos"}, {"app": "jetbrains-.*", "not_app": "jetbrains-.*toolbox.*"}]},
            "players": {"kind": "app", "rules": ["totem"]},
        }
        got = {c["id"]: (c["context"]["app"], c["context"]["title"], c["steps"][0][1]) for c in group_cases.group_cases(groups)}
        self.assertEqual(
            got,
            {
                "groups.dialogs/1": ("totem", "", ["dialogs", "players"]),
                "groups.dialogs/1/not-title": ("totem", "videos", ["players"]),
                "groups.dialogs/2": ("jetbrains-x", "", ["dialogs"]),
                "groups.dialogs/2/not-app": ("jetbrains-xtoolboxx", "", []),
                "groups.players/1": ("totem", "", ["dialogs", "players"]),
            },
        )

    def test_an_excluded_window_another_rule_takes_back_stays_in(self):
        groups = {"g": {"kind": "app", "rules": [{"app": "totem", "not_title": "videos"}, {"app": "totem", "title": "videos"}]}}
        got = {c["id"]: c["steps"][0][1] for c in group_cases.group_cases(groups)}
        self.assertEqual(got["groups.g/1/not-title"], ["g"])

    def test_an_exclusion_with_a_title_samples_inside_it(self):
        rule = {"app": "a", "title": "x.*", "not_title": "xy"}
        self.assertEqual(group_cases.excluded_windows(rule), [("not-title", "a", "xy")])
        self.assertEqual(group_cases.excluded_windows("a"), [])
        self.assertEqual(group_cases.excluded_windows({"app": "a", "title": "b"}), [])

    def test_an_exclusion_no_window_can_show_is_an_error(self):
        for rule in (
            {"app": "a", "not_app": "b"},  # the not_app sample misses `app`
            {"app": "a", "title": "x", "not_title": "y"},  # misses `title`
        ):
            with self.subTest(rule=rule), self.assertRaises(cases.CaseError):
                group_cases.group_cases({"g": {"kind": "app", "rules": [rule]}})

SECTION = """# Test file

### Every app
Section: `gui.all` · Slot: `keymaps/90-general-gui.toml` · position 1
Context: `{ context = "gui" }`
Test: `{ app = "org.gnome.Calculator" }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Cmd-Q` | `Alt-F4` | quit | |
"""


class Reader(unittest.TestCase):
    def read(self, text):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "every-app.md"
            p.write_text(text, encoding="utf-8")
            return inventory.read_file(p)

    def test_a_section(self):
        (sec,) = self.read(SECTION)
        self.assertEqual((sec.id, sec.slot, sec.position), ("gui.all", "keymaps/90-general-gui.toml", 1))
        self.assertEqual([(r.combo, r.output) for r in sec.rows], [("Cmd-Q", "Alt-F4")])

    def test_a_section_without_its_section_line_is_an_error(self):
        with self.assertRaises(inventory.InventoryError):
            self.read(SECTION.replace("Section: `gui.all` · Slot: `keymaps/90-general-gui.toml` · position 1\n", ""))

    def test_a_malformed_row_is_an_error(self):
        with self.assertRaises(inventory.InventoryError):
            self.read(SECTION.replace("| `Cmd-Q` | `Alt-F4` | quit | |", "| `Cmd-Q` | Alt-F4 |"))

    def test_a_table_line_that_is_not_a_row_is_an_error(self):
        # R-X-E-5: a section with another good row must still refuse these.
        good = "| `Cmd-Q` | `Alt-F4` | quit | |"
        for bad in ("| Cmd-N | `Ctrl-H` | | |", "|`Cmd-N` | `Ctrl-H` | | |", "| `Cmd-N` | `Ctrl-H` |", "|"):
            with self.subTest(bad=bad), self.assertRaises(inventory.InventoryError) as e:
                self.read(SECTION.replace(good, good + "\n" + bad))
            self.assertIn("malformed row", str(e.exception))
            with self.subTest(bad=bad, first=True), self.assertRaises(inventory.InventoryError):
                self.read(SECTION.replace(good, bad + "\n" + good))

    def test_the_header_and_separator_are_not_rows(self):
        text = SECTION.replace("|---|---|---|---|", "| :--- | --- | ---: | :-: |")
        (sec,) = self.read(text)
        self.assertEqual([r.combo for r in sec.rows], ["Cmd-Q"])
        # Without a separator, the header is a malformed row.
        with self.assertRaises(inventory.InventoryError):
            self.read(SECTION.replace("|---|---|---|---|\n", ""))


class Shadows(unittest.TestCase):
    def test_a_one_sided_combo_falls_back_to_the_side_less_row(self):
        sec = inventory.Section("f.md", "t", "terminals.general", "keymaps/60-terminals.toml", 1, {}, [])
        sec.rows.append(inventory.Row("Option-Backspace", "Ctrl-W", "", ""))
        row = cases.shadow_row({"terminals.general": sec}, "terminals.general", "LOption-Backspace")
        self.assertEqual(row.output, "Ctrl-W")
        with self.assertRaises(cases.CaseError):
            cases.shadow_row({"terminals.general": sec}, "terminals.general", "Cmd-W")
        with self.assertRaises(cases.CaseError):
            cases.shadow_row({}, "nope", "Cmd-W")

    def test_raw_twin_needs_a_side_less_cmd(self):
        self.assertEqual(cases.raw_twin("Shift-Cmd-N"), "Shift-RawCtrl-N")
        with self.assertRaises(cases.CaseError):
            cases.raw_twin("Option-N")


if __name__ == "__main__":
    unittest.main()
