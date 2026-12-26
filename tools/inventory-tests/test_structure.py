"""Tests for the structure tree (structure.py). Run:
python3 -I -B -m unittest discover -s tools/inventory-tests
"""

import sys
import tomllib
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import inventory  # noqa: E402
import structure  # noqa: E402


def sec(sid, slot, pos, context, rows):
    s = inventory.Section("x.md", "t", sid, slot, pos, context, [{"app": "x"}])
    s.rows = [inventory.Row(c, o, "", "") for c, o in rows]
    return s


class Structure(unittest.TestCase):
    def test_keymap_sections_in_slot_and_position_order(self):
        a = sec("apps.b", "keymaps/30-apps.toml", 2, {"app": "b", "feature": "macos_globals"}, [("Cmd-Q", "Alt-F4")])
        b = sec("apps.a", "keymaps/30-apps.toml", 1, {"app": "a", "not_title": "@t", "numlock": False}, [("Shift-Cmd-Left", "bind(Ctrl-Tab)"), ("Cmd-W", "Ctrl-W")])
        files = structure.files([a, b], "abc1234")
        self.assertEqual(list(files), ["keymaps/30-apps.toml"])
        text = files["keymaps/30-apps.toml"]
        self.assertIn("keys-inventory at abc1234", text)
        self.assertLess(text.index("# apps.a"), text.index("# apps.b"))
        doc = tomllib.loads(text)
        self.assertEqual([k["name"] for k in doc["keymap"]], ["apps.a", "apps.b"])
        self.assertEqual(doc["keymap"][0]["when"], {"app": "a", "not_title": "@t", "numlock": False})
        self.assertEqual(doc["keymap"][0]["map"], {"Shift-Cmd-Left": "ignore", "Cmd-W": "ignore"})

    def test_code_points_in_a_context_become_characters(self):
        s = sec("deadkeys.x", "keymaps/10-deadkeys.toml", 1, {"state": {"deadkey": ["U+00B4", "U+030F"]}}, [("A", "Ctrl-A")])
        doc = tomllib.loads(structure.files([s], "r")["keymaps/10-deadkeys.toml"])
        self.assertEqual(doc["keymap"][0]["when"], {"state": {"deadkey": ["´", "̏"]}})

    def test_modmap_targets(self):
        plain = sec("modmaps.p", "modmaps/10-hardware.toml", 1, {"context": "gui"}, [("Kp1", "key(1)"), ("CapsLock", "role(Cmd)"), ("Menu", "raw(RightAlt)")])
        multi = sec("modmaps.m", "modmaps/20-multipurpose.toml", 1, {}, [("CapsLock", "multipurpose(tap=Esc, hold=raw(LeftCtrl))")])
        files = structure.files([plain, multi], "r")
        doc = tomllib.loads(files["modmaps/10-hardware.toml"])
        self.assertEqual(doc["modmap"][0]["map"], {"KP1": "1", "CAPSLOCK": "Cmd", "MENU": {"raw": "RIGHTALT"}})
        doc = tomllib.loads(files["modmaps/20-multipurpose.toml"])
        self.assertNotIn("when", doc["multipurpose"][0])
        self.assertEqual(doc["multipurpose"][0]["map"], {"CAPSLOCK": {"tap": "ESC", "hold": {"raw": "LEFTCTRL"}}})

    def test_built_in_role_sections_give_an_empty_file(self):
        s = sec("roles.apple.gui", "modmaps/40-roles.toml", 1, {}, [("LeftMeta", "role(Cmd)")])
        text = structure.files([s], "r")["modmaps/40-roles.toml"]
        self.assertEqual(tomllib.loads(text), {})
        self.assertIn("roles.apple.gui", text)

    def test_a_g3_row_also_gets_its_raw_ctrl_twin(self):
        s = sec("editors.x", "keymaps/45-editors.toml", 1, {}, [("Cmd-G", "Ctrl-G")])
        s.rows[0].why = "Also matches a Ctrl with no role (gaps.md G3)."
        doc = tomllib.loads(structure.files([s], "r")["keymaps/45-editors.toml"])
        self.assertEqual(list(doc["keymap"][0]["map"]), ["Cmd-G", "RawCtrl-G"])

    def test_an_override_replaces_a_sections_tables(self):
        s = sec("modmaps.m", "modmaps/20-multipurpose.toml", 1, {}, [("CapsLock", "multipurpose(tap=Esc, hold=role(Cmd))")])
        tables = '[[multipurpose]]\nname = "modmaps.m"\n[multipurpose.map]\nCAPSLOCK = { tap = "ESC", hold = "Cmd" }\n'
        o = {"section": "modmaps.m", "reason": "split  on\npurpose", "literal": "gui", "tables": tables}
        text = structure.files([s], "r", [o])["modmaps/20-multipurpose.toml"]
        self.assertIn("# modmaps.m\n# Override: split on purpose.\n[[multipurpose]]", text)
        self.assertEqual(tomllib.loads(text)["multipurpose"][0]["map"], {"CAPSLOCK": {"tap": "ESC", "hold": "Cmd"}})
        bad = [
            {**o, "section": "modmaps.nope"},
            {**o, "reason": ""},
            {k: v for k, v in o.items() if k != "literal"},
            {**o, "literal": ""},
            {**o, "tables": tables.replace('"modmaps.m"', '"other"')},
            {**o, "tables": "[[multipurpose"},
            {**o, "tables": ""},
        ]
        for b in bad:
            with self.subTest(o=b), self.assertRaises(structure.StructureError):
                structure.files([s], "r", [b])
        with self.assertRaises(structure.StructureError):
            structure.files([s], "r", [o, o])

    # R-FX2-1: an override is tied to its section's Context and rows.
    SPLIT = {"context": ["gui", "terminal"], "kbtype": ["apple", "windows"], "setting": {"capslock_mode": "x"}}

    LITERAL = '{ raw = "LEFTCTRL" }'

    def split(self, *whens, keys=("CAPSLOCK",), kind="multipurpose", tap="ESC", literal=LITERAL, other='"Ctrl"'):
        """Tables for `whens`: a table that takes in the gui context holds
        `literal`, any other `other`."""
        out = []
        for w in whens:
            out.append(f'[[{kind}]]\nname = "modmaps.s"')
            if w is not None:
                out.append(f"when = {structure.show.toml_value(w)}")
            out.append(f"[{kind}.map]")
            c = structure.contexts(w or {})
            hold = literal if c is None or "gui" in c else other
            out.extend(f'{k} = {{ tap = "{tap}", hold = {hold} }}' if kind == "multipurpose" else f"{k} = {hold}" for k in keys)
        return {"section": "modmaps.s", "reason": "split", "literal": "gui", "tables": "\n".join(out)}

    def split_section(self, context=None, rows=(("CapsLock", "multipurpose(tap=Esc, hold=raw(LeftCtrl))"),)):
        return sec("modmaps.s", "modmaps/20-multipurpose.toml", 1, self.SPLIT if context is None else context, list(rows))

    def gui(self, **kw):
        return {**self.SPLIT, "context": "gui", **kw}

    def term(self, **kw):
        return {**self.SPLIT, "context": "terminal", **kw}

    def test_an_override_that_splits_its_section_by_context_passes(self):
        s = self.split_section()
        text = structure.files([s], "r", [self.split(self.gui(), self.term())])["modmaps/20-multipurpose.toml"]
        self.assertEqual(len(tomllib.loads(text)["multipurpose"]), 2)
        # One table for both contexts, and a section with no context at all.
        structure.files([s], "r", [self.split(self.SPLIT)])
        bare = self.split_section(context={"kbtype": ["apple"]})
        structure.files([bare], "r", [self.split({"kbtype": ["apple"]})])

    def test_an_override_whose_section_changed_is_refused(self):
        ibm = self.split_section(context={**self.SPLIT, "kbtype": ["apple", "windows", "ibm"]})
        new_row = self.split_section(rows=[("CapsLock", "multipurpose(tap=Esc, hold=raw(LeftCtrl))"), ("Enter", "multipurpose(tap=Enter, hold=role(Ctrl))")])
        remote = self.split_section(context={**self.SPLIT, "context": ["gui", "terminal", "remote"]})
        gui_only = self.split_section(context={**self.SPLIT, "context": "gui"})
        no_ctx = self.split_section(context={k: v for k, v in self.SPLIT.items() if k != "context"})
        for s in (ibm, new_row, remote, gui_only, no_ctx):
            with self.subTest(context=s.context, rows=len(s.rows)), self.assertRaises(structure.StructureError):
                structure.files([s], "r", [self.split(self.gui(), self.term())])

    def test_an_override_that_drifts_from_its_section_is_refused(self):
        s = self.split_section()
        bad = [
            self.split(self.gui(), self.term(numlock=False)),
            self.split(self.gui(), {k: v for k, v in self.term().items() if k != "kbtype"}),
            self.split(self.gui(kbtype=["apple"]), self.term()),
            self.split(self.gui()),
            self.split(self.gui(), None),
            self.split(self.gui(), self.term(), keys=("CAPSLOCK", "ENTER")),
            self.split(self.gui(), self.term(), keys=("ENTER",)),
            self.split(self.gui(), self.term(), kind="modmap"),
        ]
        for o in bad:
            with self.subTest(tables=o["tables"]), self.assertRaises(structure.StructureError):
                structure.files([s], "r", [o])

    # R-X2-E-3: an override is tied to its section's row targets.
    def test_an_override_whose_row_target_changed_is_refused(self):
        for hold in ("raw(RightCtrl)", "role(Ctrl)", "raw(LeftAlt)", "role(Cmd)"):
            s = self.split_section(rows=[("CapsLock", f"multipurpose(tap=Esc, hold={hold})")])
            with self.subTest(hold=hold), self.assertRaisesRegex(structure.StructureError, "`CAPSLOCK` in the `gui` table"):
                structure.files([s], "r", [self.split(self.gui(), self.term())])
        tab = self.split_section(rows=[("CapsLock", "multipurpose(tap=Tab, hold=raw(LeftCtrl))")])
        with self.assertRaisesRegex(structure.StructureError, "taps 'ESC', the section's row taps 'TAB'"):
            structure.files([tab], "r", [self.split(self.gui(), self.term())])

    def test_an_override_that_changes_a_target_outside_the_split_is_refused(self):
        s = self.split_section()
        bad = [
            # The literal table's hold changed.
            (self.split(self.gui(), self.term(), literal='{ raw = "RIGHTCTRL" }'), "in the `gui` table"),
            (self.split(self.gui(), self.term(), literal='"Ctrl"'), "in the `gui` table"),
            # A tap changed, in every table or in one.
            (self.split(self.gui(), self.term(), tap="TAB"), "taps 'TAB'"),
            ({**self.split(self.gui(), self.term()), "tables": self.split(self.gui(), self.term())["tables"].replace('tap = "ESC", hold = "Ctrl"', 'tap = "TAB", hold = "Ctrl"')}, "taps 'TAB'"),
            # An entry that is not a tap and hold.
            (self.bare_terminal(), "taps None"),
            # The literal context in no table, or in two.
            ({**self.split(self.gui(), self.term()), "literal": "remote"}, "0 tables take in the `remote` context"),
            (self.split(self.gui(), self.SPLIT), "2 tables take in the `gui` context"),
        ]
        for o, msg in bad:
            with self.subTest(tables=o["tables"], literal=o["literal"]), self.assertRaisesRegex(structure.StructureError, msg):
                structure.files([s], "r", [o])

    def bare_terminal(self):
        """The split with the terminal entry a bare target, not a tap and hold."""
        o = self.split(self.gui(), self.term())
        return {**o, "tables": o["tables"].replace('{ tap = "ESC", hold = "Ctrl" }', '"Ctrl"')}

    def test_the_split_may_change_the_hold_outside_the_literal_table(self):
        s = self.split_section()
        for other in ('"Ctrl"', '"Cmd"', '{ raw = "LEFTCTRL" }'):
            with self.subTest(other=other):
                structure.files([s], "r", [self.split(self.gui(), self.term(), other=other)])
        # Plain modmaps: only the literal table's targets are compared.
        plain = self.split_section(rows=[("CapsLock", "raw(LeftCtrl)")])
        structure.files([plain], "r", [self.split(self.gui(), self.term(), kind="modmap")])
        with self.assertRaisesRegex(structure.StructureError, "in the `gui` table"):
            structure.files([plain], "r", [self.split(self.gui(), self.term(), kind="modmap", literal='"Ctrl"')])

    def test_bad_sections_are_errors(self):
        mixed = sec("modmaps.x", "modmaps/20-multipurpose.toml", 1, {}, [("A", "key(B)"), ("C", "multipurpose(tap=C, hold=role(Cmd))")])
        for bad in (
            mixed,
            sec("x.y", "settings.toml", 1, {}, [("A", "B")]),
            sec("x.y", "keymaps/../x.toml", 1, {}, [("A", "B")]),
            sec("x.y", "modmaps/1.toml", 1, {}, [("A", "multipurpose(tap=A, hold=multipurpose(tap=B, hold=role(Cmd)))")]),
        ):
            with self.subTest(slot=bad.slot), self.assertRaises(structure.StructureError):
                structure.files([bad], "r")


if __name__ == "__main__":
    unittest.main()
