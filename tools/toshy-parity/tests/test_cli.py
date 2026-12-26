import contextlib
import io
import os
import stat
import sys
import tempfile
import unittest

from parity import cli

from . import fixture
from .test_cabbie_run import FAKE


def run_cli(*args):
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        rc = cli.main(list(args))
    return rc, out.getvalue(), err.getvalue()


class Setup(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        d = self.dir.name
        self.config, self.header = fixture.write(os.path.join(d, "ref"), os.path.join(d, "x"))
        self.cabbie = os.path.join(d, "cabbie")
        with open(self.cabbie, "w") as f:
            f.write(f"#!{sys.executable}\n" + FAKE)
        os.chmod(self.cabbie, stat.S_IRWXU)
        os.environ["FAKE_LOG"] = os.path.join(d, "log")
        self.defaults = os.path.join(d, "tree")
        os.mkdir(self.defaults)
        self.base = ["--toshy", self.config, "--cabbie", self.cabbie, "--key-header", self.header,
                     "--defaults", self.defaults, "--jobs", "2"]

    def tearDown(self):
        self.dir.cleanup()
        os.environ.pop("FAKE_LOG", None)


class Errors(Setup):
    def test_refuses_output_inside_a_repository(self):
        repo = os.path.join(self.dir.name, "repo")
        os.makedirs(os.path.join(repo, ".git"))
        target = os.path.join(repo, "sub", "report.txt")
        rc, _out, err = run_cli(*self.base, "--output", target)
        self.assertEqual(rc, 2)
        self.assertIn("inside the repository", err)
        self.assertFalse(os.path.exists(target))

    def test_unknown_category(self):
        rc, _out, err = run_cli(*self.base, "--no-filter", "D7")
        self.assertEqual((rc, "D7" in err), (2, True))

    def test_missing_inputs(self):
        for flag, value, what in (("--toshy", "/nonexistent/c.py", "reference config"),
                                  ("--cabbie", "/nonexistent/cabbie", "cabbie binary"),
                                  ("--key-header", "/nonexistent/h", "key header"),
                                  ("--defaults", "/nonexistent/tree", "defaults tree")):
            args = list(self.base)
            args[args.index(flag) + 1] = value
            with self.subTest(flag=flag):
                rc, _out, err = run_cli(*args)
                self.assertEqual(rc, 2)
                self.assertIn(what, err)

    def test_a_loader_failure_is_reported(self):
        with open(self.config, "w") as f:
            f.write("from km.api import *\nraise ValueError('nope')\n")
        rc, _out, err = run_cli(*self.base)
        self.assertEqual(rc, 1)
        self.assertIn("nope", err)

    def test_a_cabbie_config_error_is_reported(self):
        os.environ["FAKE_CONFIG_ERROR"] = "1"
        try:
            rc, _out, err = run_cli(*self.base)
        finally:
            os.environ.pop("FAKE_CONFIG_ERROR")
        self.assertEqual(rc, 1)
        self.assertIn("broken", err)


class EndToEnd(Setup):
    def test_report_to_stdout(self):
        rc, out, err = run_cli(*self.base)
        self.assertEqual(rc, 0, err)
        self.assertTrue(out.startswith("toshy-parity gap report (private: never commit this output)"))
        self.assertIn("reference rules: 6 keymaps, 3 modmaps, 1 multipurpose modmaps (1 generated)", out)
        self.assertIn("(1 environment variants)", out)
        # The fake cabbie echoes each step as its output, so a reference
        # chord differs and reference silence differs too.
        self.assertIn("gui Cmd-T", out)
        self.assertIn("reference: Ctrl-Shift-T   (editor)", out)
        self.assertIn("cabbie:    Cmd-T   (role defaults)", out)
        self.assertIn("== Context gaps", out)
        self.assertIn("app=exampleterm: reference terminal, cabbie gui", out)

    def test_report_to_a_file(self):
        target = os.path.join(self.dir.name, "out", "report.txt")
        os.mkdir(os.path.dirname(target))
        rc, out, err = run_cli(*self.base, "--output", target, "--no-env-variants")
        self.assertEqual((rc, out), (0, ""), err)
        with open(target) as f:
            text = f.read()
        self.assertIn("(0 environment variants)", text)

    def test_filters_switched_off_are_listed(self):
        rc, out, _err = run_cli(*self.base, "--no-filter", "all", "--no-env-variants")
        self.assertEqual(rc, 0)
        self.assertIn("D1 off, D2 off", out)


class Helpers(unittest.TestCase):
    def test_inside_repository(self):
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, "r", ".git"))
            self.assertEqual(cli.inside_repository(os.path.join(d, "r", "a", "b.txt")),
                             os.path.join(d, "r"))
            with open(os.path.join(d, "r", "a.txt"), "w"):
                pass
            self.assertIsNotNone(cli.inside_repository(os.path.join(d, "r", "a.txt")))
            # A worktree's .git is a file.
            os.makedirs(os.path.join(d, "w"))
            with open(os.path.join(d, "w", ".git"), "w") as f:
                f.write("gitdir: elsewhere\n")
            self.assertEqual(cli.inside_repository(os.path.join(d, "w", "x")), os.path.join(d, "w"))

    def test_setting_values(self):
        self.assertIs(cli._setting_value("True"), True)
        self.assertIs(cli._setting_value("false"), False)
        self.assertEqual(cli._setting_value("12"), 12)
        self.assertEqual(cli._setting_value("Windows"), "Windows")


if __name__ == "__main__":
    unittest.main()
