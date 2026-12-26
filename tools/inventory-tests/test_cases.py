"""Tests for what each generated case checks: written state and the
deciding action. Run: python3 -I -B -m unittest discover -s tools/inventory-tests
"""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import cases  # noqa: E402
import expect  # noqa: E402
import inventory  # noqa: E402
import notation  # noqa: E402
import show  # noqa: E402

STATE = {"enter_rename": True, "deadkey": ""}


def section(rows, test=None):
    sec = inventory.Section("apps.md", "t", "apps.x", "keymaps/30-apps.toml", 1, {}, [test or {"app": "x"}])
    for combo, out in rows:
        sec.rows.append(inventory.Row(combo, out, "", ""))
    return sec


def generated(rows, test=None):
    sec = section(rows, test)
    return cases.section_cases(sec, {sec.id: sec}, {"remotes": [], "terminals": []}, "hint")


class WrittenState(unittest.TestCase):
    def test_play_writes_names_a_write_of_the_same_value(self):
        _, after, written = expect.play_writes(notation.parse("[set(enter_rename=true), bind(Alt-Tab)]"), STATE)
        self.assertEqual(after, STATE)
        self.assertEqual(written, {"enter_rename"})

    def test_only_the_branch_taken_and_a_toggle_write(self):
        keep = "latch(enter_rename, on=F2, off=[set(deadkey=\"U+00B4\"), Enter], then=keep)"
        self.assertEqual(expect.play_writes(notation.parse(keep), STATE)[2], set())
        toggle = "latch(enter_rename, on=F2, off=Enter, then=toggle)"
        self.assertEqual(expect.play_writes(notation.parse(toggle), STATE)[2], {"enter_rename"})

    def test_a_case_checks_every_variable_its_row_writes(self):
        # R-X-E-2: enter_rename starts true, so a row writing true checked
        # nothing before.
        (c,) = generated([("Cmd-Space", "[set(enter_rename=true), Alt-F1]")])
        self.assertEqual(c["state_after"], {"enter_rename": True})
        (c,) = generated([("Cmd-Q", "Alt-F4")])
        self.assertEqual(c["state_after"], {})
        (c,) = generated([("Enter", "latch(enter_rename, on=F2, off=Enter, then=toggle)")])
        self.assertEqual(c["state_after"], {"enter_rename": False})

    def test_a_multitap_case_checks_the_writes_of_its_tap(self):
        c1, c2 = generated([("Cmd-K", "multitap(Ctrl-K, set(enter_rename=true))")])
        self.assertEqual((c1["id"], c1["state_after"], c1["context"]["state"]), ("apps.x/Cmd-K/taps-1", {}, {}))
        self.assertEqual((c2["id"], c2["state_after"]), ("apps.x/Cmd-K/taps-2", {"enter_rename": True}))
        self.assertEqual(c2["context"]["state"], {"enter_rename": False})


class OppositeStart(unittest.TestCase):
    # R-FX2-3: a case starts a variable its row sets at the other value, so
    # its state_after fails when the set is lost.
    def test_a_row_setting_the_start_value_starts_at_the_opposite(self):
        (c,) = generated([("Cmd-Space", "[set(enter_rename=true), Alt-F1]")])
        self.assertEqual(c["context"]["state"], {"enter_rename": False})
        self.assertEqual((c["steps"], c["state_after"]), ([("Cmd-Space", ["Alt-F1"])], {"enter_rename": True}))
        # Both the case and its raw-ctrl twin.
        sec = section([("Cmd-Space", "[set(enter_rename=true), Alt-F1]")])
        sec.rows[0].why = "Also matches a Ctrl with no role (gaps.md G3)."
        both = cases.section_cases(sec, {sec.id: sec}, {"remotes": [], "terminals": []}, "hint")
        self.assertEqual([c["context"]["state"] for c in both], [{"enter_rename": False}] * 2)

    def test_the_section_context_is_not_changed(self):
        sec = section([("Cmd-Space", "[set(enter_rename=true), Alt-F1]"), ("Cmd-Q", "Alt-F4")])
        a, b = cases.section_cases(sec, {sec.id: sec}, {"remotes": [], "terminals": []}, "hint")
        self.assertEqual((a["context"]["state"], b["context"]["state"]), ({"enter_rename": False}, {}))

    def test_writes_that_already_change_the_value_are_left_alone(self):
        for out in ("[set(enter_rename=false), Alt-F1]", "latch(enter_rename, on=F2, off=Enter, then=toggle)", "Alt-F4"):
            with self.subTest(out=out):
                (c,) = generated([("Cmd-Space", out)])
                self.assertEqual(c["context"]["state"], {})

    def test_a_state_the_test_sets_is_kept(self):
        (c,) = generated([("Cmd-Space", "[set(enter_rename=true), Alt-F1]")], {"app": "x", "state": {"enter_rename": True}})
        self.assertEqual((c["context"]["state"], c["state_after"]), ({"enter_rename": True}, {"enter_rename": True}))

    def test_a_string_variable_is_not_preset(self):
        (c,) = generated([("Escape", '[set(deadkey=""), Escape]')])
        self.assertEqual((c["context"]["state"], c["state_after"]), ({}, {"deadkey": ""}))

    def test_no_preset_that_takes_a_branch_without_the_write(self):
        (c,) = generated([("Enter", "latch(enter_rename, on=[set(enter_rename=true), F2], off=Enter, then=keep)")])
        self.assertEqual((c["context"]["state"], c["state_after"]), ({}, {"enter_rename": True}))

    def test_a_latch_case_follows_its_preset_start(self):
        # The shipped re-arm latch for [set(v=true), bind(X)] gives the same
        # output and end state from either start (show.py).
        (c,) = generated([("Option-Tab", "[set(enter_rename=true), bind(Ctrl-Tab)]")])
        self.assertEqual(c["context"]["state"], {"enter_rename": False})
        self.assertEqual(c["state_after"], {"enter_rename": True})


def shown(text, notify_text="hint"):
    return show.action(notation.parse(text), notify_text)


class DecidingAction(unittest.TestCase):
    def test_chords_and_binds_are_told_apart(self):
        # R-X-E-4: the tokens of bind(X) and X are the same; the action is not.
        self.assertEqual(shown("bind(Shift-Ctrl-Tab)"), '{ bind = "Ctrl-Shift-TAB" }')
        self.assertEqual(shown("Shift-Ctrl-Tab"), '"Ctrl-Shift-TAB"')
        self.assertEqual(shown("Esc"), '"ESC"')
        self.assertEqual(shown("AltGr-Super-Alt-E"), '"Alt-Super-AltGr-E"')

    def test_every_form(self):
        self.assertEqual(shown("[Shift-Home, Backspace]"), '["Shift-HOME", "BACKSPACE"]')
        self.assertEqual(shown("sleep(200)"), "{ sleep_ms = 200 }")
        self.assertEqual(shown('text("tap 3")'), '{ text = "tap 3" }')
        self.assertEqual(shown('text("$5")'), '{ text = "$$5" }')
        self.assertEqual(shown("unicode(U+00E9)"), '{ unicode = "\u00e9" }')
        self.assertEqual(shown("unicode($deadkey)"), '{ unicode = "$deadkey" }')
        self.assertEqual(shown("ignore"), '"ignore"')
        self.assertEqual(shown("launcher"), '"launcher"')
        self.assertEqual(shown('set(deadkey="")'), '{ set = "deadkey", value = "" }')
        self.assertEqual(shown("set(enter_rename=false)"), '{ set = "enter_rename", value = false }')
        self.assertEqual(
            shown("latch(enter_rename, on=F2, off=Enter, then=toggle)"),
            '{ latch = "enter_rename", on = "F2", off = "ENTER", then = "toggle" }',
        )
        self.assertEqual(shown("multitap(Ctrl-K, builtin(diagnostics))"), '{ multitap = ["Ctrl-K", { builtin = "diagnostics" }] }')
        self.assertEqual(shown("log(<line>)"), '{ builtin = "log_context" }')
        self.assertEqual(shown("notify(font_hint)", "Say \"hi\""), '{ notify = "Say \\"hi\\"" }')

    def test_quoting_escapes_controls_and_dollars(self):
        self.assertEqual(show.quoted("a\n\t\r\x01\x7f\x9f\u00a0b"), '"a\\n\\t\\r\\u0001\\u007F\\u009F\u00a0b"')
        self.assertEqual(show.literal("$x"), '"$$x"')
        self.assertEqual(show.literal("x$"), '"x$"')

    def test_set_then_bind_is_written_as_the_shipped_latch(self):
        b = '{ bind = "Alt-TAB" }'
        want = f'{{ latch = "enter_rename", on = {b}, off = {{ latch = "enter_rename", on = {b}, off = {b}, then = "toggle" }}, then = "keep" }}'
        self.assertEqual(shown("[set(enter_rename=true), bind(Alt-Tab)]"), want)
        # Any other sequence stays a sequence.
        self.assertEqual(shown("[set(enter_rename=false), bind(Alt-Tab)]"), '[{ set = "enter_rename", value = false }, { bind = "Alt-TAB" }]')
        self.assertEqual(shown("[bind(Alt-Tab), set(enter_rename=true)]"), '[{ bind = "Alt-TAB" }, { set = "enter_rename", value = true }]')

    def test_cases_carry_the_action_of_their_row_or_tap(self):
        (c,) = generated([("Shift-Cmd-Left", "bind(Ctrl-Shift-Tab)")])
        self.assertEqual(c["action"], '{ bind = "Ctrl-Shift-TAB" }')
        c1, c2 = generated([("Cmd-K", "multitap(Ctrl-K, Ctrl-L)")])
        self.assertEqual((c1["action"], c2["action"]), ('"Ctrl-K"', '"Ctrl-L"'))

    def test_an_override_of_a_keymap_case_must_give_its_action(self):
        (c,) = generated([("Cmd-Q", "Alt-F4")])
        with self.assertRaises(cases.CaseError):
            cases.apply_overrides([c], [{"id": c["id"], "expect": ["Ctrl-Q"], "reason": "r"}])
        cases.apply_overrides([c], [{"id": c["id"], "expect": ["Ctrl-Q"], "action": '"Ctrl-Q"', "reason": "r"}])
        self.assertEqual((c["steps"][0][1], c["action"]), (["Ctrl-Q"], '"Ctrl-Q"'))


if __name__ == "__main__":
    unittest.main()
