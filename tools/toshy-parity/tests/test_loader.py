"""End to end through the loader process, on the self-written fixture."""

import os
import tempfile
import unittest

from parity.loader_process import LoaderError, run_loader

from . import fixture


class Loaded(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory()
        cls.root = os.path.join(cls.dir.name, "ref")
        cls.outside = os.path.join(cls.dir.name, "outside-write")
        cls.config, cls.header = fixture.write(cls.root, cls.outside)
        cls.before = fixture.listing(cls.root)
        cls.result = run_loader(cls.request())

    @classmethod
    def tearDownClass(cls):
        cls.dir.cleanup()

    @classmethod
    def request(cls, **kw):
        return dict({"ref_root": cls.root, "config": cls.config, "key_header": cls.header,
                     "probe_key": "J"}, **kw)

    def indices(self, result, app, kbtype="apple", title="", multi_lang=False):
        found = [i for i, c in enumerate(result["contexts"])
                 if (c["app"], c["kbtype"], c["title"], c["multi_lang"], c["numlock"])
                 == (app, kbtype, title, multi_lang, False)]
        if not found:
            self.fail(f"no context {app} {kbtype} {title!r}")
        return found

    def case(self, steps, app="exampleeditor", title="Main", taps=1, result=None, **kw):
        result = result or self.result
        found = self.indices(result, app, title=title, **kw)
        for c in result["cases"]:
            if c["ctx"] in found and c["steps"] == steps and c["taps"] == taps:
                return c["toshy"]
        self.fail(f"no case {steps} in {app}")

    def has_case(self, steps, app, title="", result=None, **kw):
        result = result or self.result
        found = self.indices(result, app, title=title, **kw)
        return any(c["ctx"] in found and c["steps"] == steps for c in result["cases"])

    def test_rules_are_recorded(self):
        self.assertEqual(self.result["rules"],
                         {"keymap": 6, "modmap": 3, "multipurpose": 1, "generated": 1})
        self.assertEqual(self.result["kbtypes"], ["apple", "windows"])
        self.assertEqual(self.result["features"], ["extras"])
        self.assertEqual(self.result["condition_errors"], {})

    def test_contexts_come_from_the_window_patterns(self):
        apps = {(c["app"], c["title"], c["kind"]) for c in self.result["contexts"]}
        self.assertLessEqual({("parity-generic-app", "", "gui"), ("exampleeditor", "Main", "gui"),
                              ("exampleterm", "", "terminal"), ("exampleremote", "", "remote")}, apps)

    def test_keyboard_type_comes_from_the_device_name(self):
        self.assertTrue(all(not c["forced"] for c in self.result["contexts"]))

    def test_chords_sequences_text_and_unicode(self):
        self.assertEqual(self.case(["Cmd-T"])["tokens"], ["Ctrl-Shift-T"])
        self.assertEqual(self.case(["Cmd-T"])["rule_name"], "editor")
        self.assertEqual(self.case(["Cmd-Shift-N"])["tokens"], ["Ctrl-N", "sleep(250)", "ENTER"])
        self.assertEqual(self.case(["Ctrl-J"])["tokens"], ["Shift-H", "I", "Shift-1"])
        self.assertEqual(self.case(["Cmd-U"])["tokens"], ["Ctrl-Shift-U", "E", "9", "SPACE"])

    def test_ignore_and_bind(self):
        self.assertEqual(self.case(["Cmd-I"])["tokens"], [])
        self.assertEqual(self.case(["Cmd-E"])["tokens"], [])
        tab = self.case(["Cmd-TAB"])
        self.assertEqual((tab["tokens"], tab["bind"]), (["Alt-TAB"], True))

    def test_title_matters(self):
        self.assertFalse(self.has_case(["Cmd-T"], "exampleeditor"))

    def test_state_change_and_sequence(self):
        first = self.case(["Cmd-M"])
        self.assertEqual((first["tokens"], first["state_changed"]), ([], True))
        self.assertIn("toggle", first["origins"])
        self.assertEqual(self.case(["Cmd-M", "Cmd-K"])["tokens"], ["Ctrl-K"])
        self.assertEqual(self.case(["Cmd-M", "Cmd-M"])["tokens"], [])
        self.assertFalse(self.has_case(["Cmd-K"], "exampleeditor", "Main"))

    def test_multitap_levels(self):
        self.assertEqual(self.case(["Cmd-Shift-X"], taps=1)["tokens"], ["Ctrl-X"])
        self.assertEqual(self.case(["Cmd-Shift-X"], taps=2)["tokens"], ["Ctrl-Y"])

    def test_level3_helper(self):
        self.assertEqual(self.case(["Option-A"])["tokens"], ["AltGr-A"])
        self.assertEqual(self.case(["Option-Shift-B"])["tokens"], ["Shift-AltGr-B"])
        self.assertFalse(self.has_case(["ROption-A"], "exampleeditor", "Main"))
        self.assertFalse(self.has_case(["Option-A"], "exampleterm"))

    def test_terminal_ctrl_is_left_ctrl(self):
        self.assertEqual(self.case(["Cmd-C"], "exampleterm", "")["tokens"], ["Ctrl-Shift-C"])
        self.assertEqual(self.case(["Ctrl-C"], "exampleterm", "")["tokens"], ["Ctrl-C"])

    def test_remote_contexts_use_physical_keys(self):
        self.assertEqual(self.case(["keys:RIGHTCTRL+V"], "exampleremote", "")["tokens"], ["Ctrl-V"])

    def test_key_probes(self):
        probe = dict(app="parity-generic-app", title="")
        self.assertEqual(self.case(["keys:RIGHTSHIFT+J"], **probe)["tokens"], ["Ctrl-J"])
        self.assertEqual(self.case(["keys:CAPSLOCK+J"], **probe)["tokens"], ["Super-J"])
        self.assertEqual(self.case(["keys:LEFTMETA+J"], **probe)["tokens"], ["Super-J"])
        self.assertEqual(self.case(["keys:TAB"], **probe)["tokens"], ["TAB"])
        self.assertEqual(self.case(["keys:TAB+J"], **probe)["tokens"], ["Ctrl-J"])
        self.assertEqual(self.case(["keys:LEFTALT"], **probe)["tokens"], ["LEFTALT"])

    def test_multi_lang_twins(self):
        found = self.indices(self.result, "parity-generic-app", multi_lang=True)
        twins = [c for c in self.result["cases"] if c["ctx"] in found]
        self.assertTrue(twins)
        self.assertFalse(any(c["multi_lang_quirk"] for c in twins))

    def test_env_values_are_found(self):
        self.assertEqual(self.result["env_values"]["desktop"], ["exampledesk"])

    def test_the_sandbox_blocked_every_reach_outside(self):
        blocked = " | ".join(self.result["blocked"])
        for what in ("program start", "write:", "socket connect", "database open"):
            self.assertIn(what, blocked)
        self.assertFalse(os.path.exists(self.outside))

    def test_the_reference_tree_is_untouched(self):
        self.assertEqual(fixture.listing(self.root), self.before)

    def test_env_variant_loads_conditional_rules(self):
        r = run_loader(self.request(reduced=True, env={"desktop": "exampledesk"},
                                    toshy_env={"DESKTOP_ENV": "exampledesk"}))
        self.assertEqual(r["rules"]["keymap"], 7)
        self.assertEqual(self.case(["Cmd-Q"], "parity-generic-app", "", result=r)["tokens"], ["Alt-F4"])
        self.assertEqual({c["desktop"] for c in r["contexts"]}, {"exampledesk"})
        self.assertEqual({c["kbtype"] for c in r["contexts"]}, {"apple"})

    def test_features_off_and_kbtype_and_app_filters(self):
        r = run_loader(self.request(features_off=["extras"], kbtypes=["windows"], apps=["exampleeditor"]))
        self.assertEqual({c["kbtype"] for c in r["contexts"]}, {"windows"})
        self.assertEqual({c["app"] for c in r["contexts"]}, {"parity-generic-app", "exampleeditor"})
        self.assertFalse(self.has_case(["Option-A"], "exampleeditor", "Main", result=r, kbtype="windows"))
        self.assertTrue(self.has_case(["Cmd-T"], "exampleeditor", "Main", result=r, kbtype="windows"))


class Failures(unittest.TestCase):
    def run_config(self, text):
        with tempfile.TemporaryDirectory() as d:
            config, header = fixture.write(os.path.join(d, "ref"), os.path.join(d, "x"), config=text)
            return run_loader({"ref_root": os.path.join(d, "ref"), "config": config, "key_header": header})

    def test_a_config_that_raises(self):
        with self.assertRaisesRegex(LoaderError, r"ZeroDivisionError.*config line 3"):
            self.run_config("from km.api import *\n\n1 / 0\n")

    def test_a_config_without_an_api_import(self):
        with self.assertRaisesRegex(LoaderError, "import \\*"):
            self.run_config("x = 1\n")

    def test_a_config_that_exits(self):
        with self.assertRaisesRegex(LoaderError, "exited"):
            self.run_config("from km.api import *\nimport sys\nsys.exit(3)\n")


if __name__ == "__main__":
    unittest.main()
