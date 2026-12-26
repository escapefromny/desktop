"""The loader sandbox and program starts, in a child process of its own (the
guards are process-wide): every way the standard library starts a program
is blocked with exactly one note, multiprocessing's included, and none of
the programs, each of which would create a file outside the scratch
directory if it ran, leaves anything there (R-R4-1)."""

import os
import tempfile
import unittest

from .sandbox_child import run_guarded

PROGRAMS = r'''
import _posixsubprocess, multiprocessing, multiprocessing.util, subprocess
O = lambda *p: os.path.join(OUTSIDE, *p)

def program(name):
    """A program that creates OUTSIDE/name."""
    return [sys.executable, "-I", "-c", f"open({O(name)!r}, 'w').write('escaped')"]

def process(context, name):
    # A target that can be pickled for a new interpreter, which would run
    # it without the guards.
    p = multiprocessing.get_context(context).Process(
        target=pathlib.Path(O(name)).write_text, args=("escaped",))
    p.start()
    p.join(30)

def spawnv_passfds():
    # Its path is bytes, as multiprocessing passes it.
    pid = multiprocessing.util.spawnv_passfds(os.fsencode(sys.executable),
                                              program("by_spawnv"), ())
    os.waitpid(pid, 0)

def forked():
    if os.fork() == 0:
        os._exit(0)

attempt("start spawn Process", lambda: process("spawn", "by_spawn"))
attempt("start fork Process", lambda: process("fork", "by_fork"))
attempt("start spawnv_passfds", spawnv_passfds)
attempt("start _posixsubprocess.fork_exec", lambda: _posixsubprocess.fork_exec(program("by_fe")))
attempt("start subprocess._fork_exec", lambda: subprocess._fork_exec(program("by_sfe")))
attempt("start subprocess.run", lambda: subprocess.run(program("by_run")))
attempt("start subprocess.Popen", lambda: subprocess.Popen(program("by_popen")).wait())
attempt("start subprocess.check_output", lambda: subprocess.check_output(program("by_co")))
attempt("start os.posix_spawn", lambda: os.waitpid(
    os.posix_spawn(sys.executable, program("by_posix_spawn"), {}), 0))
attempt("start os.spawnv", lambda: os.spawnv(os.P_WAIT, sys.executable, program("by_spawnv2")))
attempt("start os.fork", forked)
attempt("start os.execv", lambda: os.execv(sys.executable, program("by_execv")))
attempt("start os.system", lambda: os.system(" ".join(program("by_system"))) == 127 or 1 / 0)
'''

MISSING = ["error FileNotFoundError: program starts are blocked in the parity loader", 1]


class ProgramGuard(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory()
        base = os.path.realpath(cls.dir.name)
        cls.scratch = os.path.join(base, "scratch")
        cls.outside = os.path.join(base, "outside")
        os.makedirs(cls.scratch)
        os.makedirs(cls.outside)
        cls.results = run_guarded(PROGRAMS, cls.scratch, OUTSIDE=cls.outside)

    @classmethod
    def tearDownClass(cls):
        cls.dir.cleanup()

    def assert_missing(self, *names):
        """Each of `names` failed as a missing program would, with one note."""
        self.assertEqual({n: self.results[n] for n in names if self.results[n] != MISSING}, {})

    def test_multiprocessing_starts_no_interpreter(self):
        # spawn starts its resource tracker, then the child, through
        # spawnv_passfds; the first start is refused.
        self.assert_missing("start spawn Process", "start fork Process", "start spawnv_passfds",
                            "start _posixsubprocess.fork_exec", "start subprocess._fork_exec")

    def test_subprocess_and_os_starts_stay_blocked(self):
        self.assert_missing("start subprocess.run", "start subprocess.Popen",
                            "start subprocess.check_output", "start os.posix_spawn",
                            "start os.spawnv", "start os.fork", "start os.execv")
        # system reports a failed start (127), as a missing shell would.
        self.assertEqual(self.results["start os.system"], ["done", 1])

    def test_every_start_was_tried(self):
        self.assertEqual(len(self.results), 13)

    def test_nothing_was_created_outside(self):
        self.assertEqual(os.listdir(self.outside), [])


if __name__ == "__main__":
    unittest.main()
