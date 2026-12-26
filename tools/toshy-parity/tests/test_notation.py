import unittest

from parity import notation as N


class MacStep(unittest.TestCase):
    def test_roles_are_written_in_cabbie_order(self):
        self.assertEqual(N.mac_step({"Shift", "Cmd"}, "N"), "Cmd-Shift-N")
        self.assertEqual(N.mac_step({"RShift", "Option", "Cmd"}, "I"), "Cmd-Option-RShift-I")
        self.assertEqual(N.mac_step({"ROption", "Shift", "Cmd"}, "I"), "Cmd-Shift-ROption-I")
        self.assertEqual(N.mac_step({"Fn", "Ctrl"}, "UP"), "Ctrl-Fn-UP")

    def test_a_bare_key(self):
        self.assertEqual(N.mac_step(set(), "ENTER"), "ENTER")

    def test_unknown_role_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "Hyper"):
            N.mac_step({"Hyper"}, "A")

    def test_parse_round_trips(self):
        roles, key = N.parse_mac_step("Cmd-Shift-ROption-I")
        self.assertEqual((roles, key), ({"Cmd", "Shift", "ROption"}, "I"))
        self.assertEqual(N.mac_step(roles, key), "Cmd-Shift-ROption-I")

    def test_parse_errors(self):
        for bad in ("Cmd-", "Hyper-A", "Cmd-Cmd-A", ""):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                N.parse_mac_step(bad)


class RoleTables(unittest.TestCase):
    def test_gui_reverse(self):
        self.assertEqual(N.roles_for_keys({"RIGHTCTRL", "LEFTSHIFT"}, N.GUI), {"Cmd", "Shift"})
        self.assertEqual(N.roles_for_keys({"LEFTMETA"}, N.GUI), {"Ctrl"})
        self.assertEqual(N.roles_for_keys({"LEFTALT"}, N.GUI), {"Option"})
        self.assertEqual(N.roles_for_keys({"RIGHTALT"}, N.GUI), {"ROption"})
        self.assertEqual(N.roles_for_keys(set(), N.GUI), set())

    def test_terminal_reverse_uses_left_ctrl_for_ctrl(self):
        self.assertEqual(N.roles_for_keys({"LEFTCTRL"}, N.TERMINAL), {"Ctrl"})
        self.assertEqual(N.roles_for_keys({"RIGHTCTRL"}, N.TERMINAL), {"Cmd"})

    def test_unreachable_keys(self):
        self.assertIsNone(N.roles_for_keys({"LEFTCTRL"}, N.GUI))
        self.assertIsNone(N.roles_for_keys({"LEFTMETA"}, N.TERMINAL))
        self.assertIsNone(N.roles_for_keys({"RIGHTMETA"}, N.GUI))
        self.assertIsNone(N.roles_for_keys({"RIGHTCTRL"}, N.REMOTE))

    def test_two_forms_of_one_role_cannot_be_written(self):
        self.assertIsNone(N.roles_for_keys({"LEFTALT", "RIGHTALT"}, N.GUI))
        self.assertIsNone(N.roles_for_keys({"LEFTSHIFT", "RIGHTSHIFT"}, N.GUI))

    def test_forward(self):
        self.assertEqual(N.keys_for_roles({"Cmd", "Ctrl"}, N.GUI), {"RIGHTCTRL", "LEFTMETA"})
        self.assertEqual(N.keys_for_roles({"Ctrl"}, N.TERMINAL), {"LEFTCTRL"})
        self.assertEqual(N.keys_for_roles({"RCmd"}, N.GUI), {"RIGHTCTRL"})
        self.assertIsNone(N.keys_for_roles({"RCtrl"}, N.GUI))
        self.assertIsNone(N.keys_for_roles({"Cmd"}, N.REMOTE))

    def test_forward_then_reverse_is_identity_for_written_roles(self):
        for kind in (N.GUI, N.TERMINAL):
            for roles in ({"Cmd"}, {"Ctrl", "Shift"}, {"Option", "Cmd"}, {"ROption"}, {"RShift", "Fn"}):
                with self.subTest(kind=kind, roles=roles):
                    self.assertEqual(N.roles_for_keys(N.keys_for_roles(roles, kind), kind), roles)


class Tokens(unittest.TestCase):
    def test_chord_order(self):
        self.assertEqual(N.chord_token({"Shift", "Ctrl"}, "T"), "Ctrl-Shift-T")
        self.assertEqual(N.chord_token({"AltGr", "Super", "Alt"}, "E"), "Alt-Super-AltGr-E")
        self.assertEqual(N.chord_token(set(), "ESC"), "ESC")
        with self.assertRaises(ValueError):
            N.chord_token({"Cmd"}, "C")

    def test_passthrough(self):
        self.assertEqual(N.passthrough_token({"RIGHTCTRL"}, "C"), "Ctrl-C")
        self.assertEqual(N.passthrough_token({"LEFTMETA", "LEFTSHIFT"}, "J"), "Shift-Super-J")
        self.assertEqual(N.passthrough_token({"RIGHTALT"}, "E"), "AltGr-E")
        with self.assertRaises(ValueError):
            N.passthrough_token({"CAPSLOCK"}, "J")

    def test_us_strokes(self):
        self.assertEqual(N.us_stroke("a"), ("A", False))
        self.assertEqual(N.us_stroke("Q"), ("Q", True))
        self.assertEqual(N.us_stroke("7"), ("7", False))
        self.assertEqual(N.us_stroke("("), ("9", True))
        self.assertEqual(N.us_stroke(")"), ("0", True))
        self.assertEqual(N.us_stroke("?"), ("SLASH", True))
        self.assertEqual(N.us_stroke("\n"), ("ENTER", False))
        self.assertIsNone(N.us_stroke("é"))

    def test_text(self):
        self.assertEqual(N.text_tokens("aB:"), ["A", "Shift-B", "Shift-SEMICOLON"])
        self.assertEqual(N.text_tokens(""), [])

    def test_text_outside_the_layout_uses_unicode_entry(self):
        self.assertEqual(N.text_tokens("é"), N.unicode_tokens("é"))

    def test_unicode(self):
        self.assertEqual(N.unicode_tokens("é"), ["Ctrl-Shift-U", "E", "9", "SPACE"])
        self.assertEqual(N.unicode_tokens("⌘"),
                         ["Ctrl-Shift-U", "2", "3", "1", "8", "SPACE"])
        self.assertEqual(len(N.unicode_tokens("ab")), 2 * 4)


class KernelNames(unittest.TestCase):
    HEADER = """
#define KEY_RESERVED 0
#define KEY_ESC 1
#define KEY_1 2
#define KEY_LEFTBRACE 26
#define KEY_SCREENLOCK KEY_COFFEE
#define KEY_COFFEE 152
#define KEY_HANGEUL 122
#define KEY_HANGUEL KEY_HANGEUL
#define KEY_ALIAS_NUM 152
#define KEY_FN 0x1d0
#define KEY_MAX 0x2ff
#define BTN_LEFT 0x110
"""

    def test_names_by_code(self):
        names = N.kernel_key_names(self.HEADER)
        self.assertEqual(names[1], "ESC")
        self.assertEqual(names[2], "1")
        self.assertEqual(names[26], "LEFTBRACE")
        self.assertEqual(names[0x1D0], "FN")

    def test_first_numeric_definition_wins_and_aliases_are_skipped(self):
        names = N.kernel_key_names(self.HEADER)
        self.assertEqual(names[152], "COFFEE")
        self.assertNotIn("SCREENLOCK", names.values())
        self.assertNotIn("HANGUEL", names.values())

    def test_limits_and_buttons_are_not_keys(self):
        names = N.kernel_key_names(self.HEADER)
        self.assertNotIn(0, names)
        self.assertNotIn(0x2FF, names)
        self.assertNotIn(0x110, names)

    def test_empty_header_is_an_error(self):
        with self.assertRaises(ValueError):
            N.kernel_key_names("/* nothing */")


if __name__ == "__main__":
    unittest.main()
