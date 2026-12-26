import json
import os
import stat
import sys
import tempfile
import unittest

from parity import cabbie_run as R
from parity import divergences as D

FAKE = r'''
import json, os, sys
args = sys.argv[1:]
with open(os.environ["FAKE_LOG"], "a") as f:
    f.write(json.dumps(args) + "\n")
if os.environ.get("FAKE_CONFIG_ERROR"):
    print("keymaps/x.toml:1:1: broken")
    sys.exit(1)
assert args[0] == "test"
steps, flags, i = [], {}, 1
while i < len(args):
    if args[i].startswith("--"):
        flags[args[i]] = args[i + 1]
        i += 2
    else:
        steps.append(args[i])
        i += 1
if "BAD" in steps:
    print("cabbie test: bad step", file=sys.stderr)
    sys.exit(2)
print("cabbie-test 1")
print("context: gui")
print("kbtype: " + flags.get("--kbtype", "apple"))
for s in steps:
    print("step: " + s)
    if s == "STATE":
        print('  keymap: k.toml:1:1 "S": "STATE" = { set = "x", value = true }')
        print("  output: none")
    else:
        print("  defaults: " + s)
        print("  output: " + s + ("" if "--taps" not in flags else "x" + flags["--taps"]))
    print("  events: none")
'''

CTX = {"app": "viewer", "title": "", "kbtype": "apple", "device": "cabbie-test apple keyboard",
       "kind": "gui", "numlock": False, "multi_lang": False}


class ContextArgs(unittest.TestCase):
    def test_plain(self):
        self.assertEqual(R.context_args(CTX, set(D.IDS), {}, []),
                         ["--app", "viewer", "--kbtype", "apple", "--device", "cabbie-test apple keyboard",
                          "--setting", "option_chars=off"])

    def test_everything(self):
        ctx = dict(CTX, title="Win", kbtype="windows", desktop="gnome", distro="ubuntu",
                   desktop_version="45", numlock=True, multi_lang=True)
        args = R.context_args(ctx, set(D.IDS), {"throttle_pre_ms": "0"}, ["dialog_ergo"])
        self.assertEqual(args, [
            "--app", "viewer", "--title", "Win", "--kbtype", "pc", "--device", "cabbie-test apple keyboard",
            "--desktop", "gnome", "--distro", "ubuntu", "--desktop-version", "45", "--numlock", "on",
            "--setting", "multi_lang=true", "--setting", "option_chars=off", "--setting", "pc_layout=position",
            "--setting", "throttle_pre_ms=0", "--feature", "dialog_ergo=off"])

    def test_divergences_off(self):
        args = R.context_args(dict(CTX, kbtype="windows"), set(), {}, [])
        self.assertEqual(args, ["--app", "viewer", "--kbtype", "pc", "--device", "cabbie-test apple keyboard"])

    def test_operator_settings_win(self):
        args = R.context_args(dict(CTX, kbtype="windows"), set(D.IDS), {"pc_layout": "label"}, [])
        self.assertIn("pc_layout=label", args)
        self.assertNotIn("pc_layout=position", args)


class Runner(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.bin = os.path.join(self.dir.name, "cabbie")
        with open(self.bin, "w") as f:
            f.write(f"#!{sys.executable}\n" + FAKE)
        os.chmod(self.bin, stat.S_IRWXU)
        self.log = os.path.join(self.dir.name, "log")
        os.environ["FAKE_LOG"] = self.log
        os.environ.pop("FAKE_CONFIG_ERROR", None)
        self.runner = R.Runner(self.bin, self.dir.name)

    def tearDown(self):
        self.dir.cleanup()
        os.environ.pop("FAKE_LOG", None)
        os.environ.pop("FAKE_CONFIG_ERROR", None)

    def calls(self):
        with open(self.log) as f:
            return [json.loads(line) for line in f]

    def test_one_run_for_independent_steps(self):
        out = self.runner.singles(["--app", "a"], ["A", "B", "C"])
        self.assertEqual({k: v[1].output for k, v in out.items()}, {"A": ["A"], "B": ["B"], "C": ["C"]})
        self.assertEqual({v[0] for v in out.values()}, {"gui"})
        self.assertEqual(len(self.calls()), 1)

    def test_restarts_after_a_step_that_sets_state(self):
        out = self.runner.singles([], ["A", "STATE", "B", "C"])
        self.assertEqual(out["STATE"][1].output, [])
        self.assertEqual(out["C"][1].output, ["C"])
        self.assertEqual([c[1:] for c in self.calls()], [["A", "STATE", "B", "C"], ["B", "C"]])

    def test_state_step_last_needs_no_restart(self):
        self.runner.singles([], ["A", "STATE"])
        self.assertEqual(len(self.calls()), 1)

    def test_usage_error_is_narrowed_to_the_bad_step(self):
        out = self.runner.singles([], ["A", "B", "BAD", "C", "D"])
        self.assertEqual(out["BAD"], (None, None, "cabbie test: bad step"))
        for s in "ABCD":
            self.assertEqual(out[s][1].output, [s])
        self.assertLessEqual(len(self.calls()), 7)

    def test_taps_flag(self):
        out = self.runner.singles([], ["A"], taps=3)
        self.assertEqual(out["A"][1].output, ["Ax3"])
        self.assertEqual(self.calls()[0][-3:], ["--taps", "3", "A"])

    def test_config_error_stops_everything(self):
        os.environ["FAKE_CONFIG_ERROR"] = "1"
        runner = R.Runner(self.bin, self.dir.name)      # takes the environment when made
        with self.assertRaisesRegex(R.CabbieConfigError, "broken"):
            runner.singles([], ["A"])

    def test_sequence_reports_the_last_step(self):
        kind, res, err = self.runner.sequence([], ["STATE", "B"])
        self.assertEqual((kind, res.step, res.output, err), ("gui", "B", ["B"], None))
        kind, res, err = self.runner.sequence([], ["BAD", "B"])
        self.assertEqual((kind, res, err), (None, None, "cabbie test: bad step"))

    def test_runs_with_the_given_home(self):
        self.assertEqual(self.runner.env["HOME"], self.dir.name)

    def test_steps_may_not_look_like_flags(self):
        with self.assertRaises(ValueError):
            self.runner.singles([], ["--app"])


class DefaultsHome(unittest.TestCase):
    def test_user_tree_points_at_the_defaults(self):
        with tempfile.TemporaryDirectory() as tree:
            with R.defaults_home(tree) as home:
                link = os.path.join(home, R.USER_TREE)
                self.assertEqual(os.path.realpath(link), os.path.realpath(tree))
            self.assertFalse(os.path.exists(home))

    def test_no_defaults_means_an_empty_home(self):
        with R.defaults_home(None) as home:
            self.assertEqual(os.listdir(home), [])


if __name__ == "__main__":
    unittest.main()
