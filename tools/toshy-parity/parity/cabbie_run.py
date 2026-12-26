"""Running `cabbie test` for the cases of one context.

Single-step cases share one run, as steps on one engine. A step whose
keymap decision changes state would leak into the next step, so the run
restarts after it. A usage error (exit 2) is narrowed down by splitting the
steps until the step at fault is alone; a config error (exit 1) stops
everything, since every result would be meaningless.
"""

import os
import subprocess
import tempfile
from contextlib import contextmanager

from . import divergences, report

USER_TREE = os.path.join(".config", "escapefromny", "keys")


class CabbieConfigError(Exception):
    """The config tree failed to load."""


@contextmanager
def defaults_home(defaults):
    """A HOME whose user tree is `defaults`, so `cabbie test` loads it on
    top of the shipped tree (which is fixed at build time)."""
    with tempfile.TemporaryDirectory(prefix="toshy-parity-home.") as home:
        if defaults is not None:
            tree = os.path.join(home, USER_TREE)
            os.makedirs(os.path.dirname(tree))
            os.symlink(os.path.abspath(defaults), tree)
        yield home


def context_args(ctx, enabled, operator_settings, features_off):
    """`cabbie test` flags for one context."""
    args = ["--app", ctx["app"]]
    if ctx.get("title"):
        args += ["--title", ctx["title"]]
    kbtype, settings = divergences.cabbie_kbtype(ctx["kbtype"], enabled)
    args += ["--kbtype", kbtype, "--device", ctx["device"]]
    for flag in ("desktop", "distro", "desktop_version"):
        if ctx.get(flag):
            args += ["--" + flag.replace("_", "-"), str(ctx[flag])]
    if ctx.get("numlock"):
        args += ["--numlock", "on"]
    settings.update(divergences.run_settings(enabled, operator_settings))
    if ctx.get("multi_lang"):
        settings["multi_lang"] = "true"
    settings.update(operator_settings)
    for k in sorted(settings):
        args += ["--setting", f"{k}={settings[k]}"]
    for f in sorted(features_off):
        args += ["--feature", f"{f}=off"]
    return args


class Runner:
    def __init__(self, binary, home, timeout=120):
        self.binary = binary
        self.env = dict(os.environ, HOME=home)
        self.timeout = timeout

    def _run(self, args, steps, taps):
        cmd = [self.binary, "test"] + args
        if taps != 1:
            cmd += ["--taps", str(taps)]
        if any(s.startswith("-") for s in steps):
            raise ValueError("a step cannot start with '-'")
        cmd += steps
        try:
            p = subprocess.run(cmd, capture_output=True, text=True, env=self.env,
                               timeout=self.timeout, start_new_session=True)
        except subprocess.TimeoutExpired:
            return 124, "", f"cabbie test timed out after {self.timeout} s"
        return p.returncode, p.stdout, p.stderr

    def _report(self, args, steps, taps):
        rc, out, err = self._run(args, steps, taps)
        if rc == 1:
            raise CabbieConfigError((out + err).strip())
        if rc != 0:
            return None, (err.strip() or f"exit {rc}")
        try:
            rep = report.parse(out)
        except report.ReportError as e:
            return None, f"unreadable report: {e}"
        if len(rep.steps) != len(steps):
            return None, f"report has {len(rep.steps)} steps for {len(steps)}"
        return rep, None

    def singles(self, args, steps, taps=1):
        """step -> (context kind, StepResult or None, error or None) for
        one-step cases run together."""
        results = {}
        pending = list(steps)
        while pending:
            rep, error = self._report(args, pending, taps)
            if rep is None:
                if len(pending) == 1:
                    results[pending[0]] = (None, None, error)
                else:
                    half = len(pending) // 2
                    for part in (pending[:half], pending[half:]):
                        results.update(self.singles(args, part, taps))
                pending = []
                continue
            rest = []
            for i, (step, res) in enumerate(zip(pending, rep.steps)):
                results[step] = (rep.context, res, None)
                if report.touches_state(res) and i + 1 < len(pending):
                    rest = pending[i + 1:]
                    break
            pending = rest
        return results

    def sequence(self, args, steps, taps=1):
        """(context kind, StepResult of the last step, error) for one
        multi-step case."""
        rep, error = self._report(args, steps, taps)
        if rep is None:
            return None, None, error
        return rep.context, rep.steps[-1], None
