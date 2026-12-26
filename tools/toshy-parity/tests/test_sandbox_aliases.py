"""Other names for the loader sandbox's guarded calls, in a child process
of its own (the guards are process-wide): a path passed by keyword is
checked like one passed by position (R-fix-R3-N1), and every guarded os
function is guarded under its `posix` name too (R-R3-C-2). Each such
write outside the scratch directory is blocked with exactly one note and
still works inside it."""

import os
import stat
import tempfile
import unittest

from .sandbox_child import run_guarded

# Each write, given its paths by keyword, outside then inside the scratch.
KEYWORDS = r'''
def writes(base, existing):
    p = lambda name: os.path.join(base, name)
    return {
        "os.mkdir": lambda: os.mkdir(path=p("mkdir")),
        "os.makedirs": lambda: os.makedirs(name=p("makedirs")),
        "os.chmod": lambda: os.chmod(path=existing, mode=0o600),
        "os.chown": lambda: os.chown(path=existing, uid=-1, gid=-1),
        "os.lchown": lambda: os.lchown(path=existing, uid=-1, gid=-1),
        "os.utime": lambda: os.utime(path=existing),
        "os.truncate": lambda: os.truncate(path=existing, length=0),
        "os.mkfifo": lambda: os.mkfifo(path=p("mkfifo")),
        "os.mknod": lambda: os.mknod(path=p("mknod")),
        "os.setxattr": lambda: os.setxattr(path=existing, attribute="user.c", value=b"x"),
        "os.removexattr": lambda: os.removexattr(path=existing, attribute="user.c"),
        "os.symlink": lambda: os.symlink(src=INSIDE_FILE, dst=p("symlink")),
        "os.link": lambda: os.link(src=INSIDE_FILE, dst=p("link")),
        "os.rename": lambda: os.rename(src=p("a"), dst=p("a2")),
        "os.replace": lambda: os.replace(src=p("b"), dst=p("b2")),
        "os.unlink": lambda: os.unlink(path=p("c")),
        "os.remove": lambda: os.remove(path=p("d")),
        "os.rmdir": lambda: os.rmdir(path=p("e")),
        "os.removedirs": lambda: os.removedirs(name=p("f")),
        "shutil.move": lambda: shutil.move(src=p("g"), dst=p("g2")),
        "shutil.rmtree": lambda: shutil.rmtree(path=p("h")),
        "shutil.copy": lambda: shutil.copy(src=INSIDE_FILE, dst=p("copy")),
    }

for where, base, existing in (("outside", OUTSIDE, OUTSIDE_FILE),
                              ("inside", SCRATCH, INSIDE_FILE)):
    for name, fn in writes(base, existing).items():
        attempt(f"{where} {name}", fn)
'''

# What the writes above act on, in both directories.
FILES = ("a", "b", "c", "d", "g")
DIRS = ("e", "f", "h")


class KeywordPaths(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory()
        base = os.path.realpath(cls.dir.name)
        cls.scratch = os.path.join(base, "scratch")
        cls.outside = os.path.join(base, "outside")
        files = {}
        for top in (cls.scratch, cls.outside):
            os.makedirs(top)
            for name in FILES + ("existing",):
                with open(os.path.join(top, name), "w") as out:
                    out.write("keep")
                os.chmod(os.path.join(top, name), 0o644)
            for name in DIRS:
                os.makedirs(os.path.join(top, name))
            files[top] = os.path.join(top, "existing")
        cls.before = sorted(os.listdir(cls.outside))
        cls.results = run_guarded(KEYWORDS, cls.scratch, OUTSIDE=cls.outside,
                                  OUTSIDE_FILE=files[cls.outside],
                                  INSIDE_FILE=files[cls.scratch])

    @classmethod
    def tearDownClass(cls):
        cls.dir.cleanup()

    def picked(self, where):
        found = {k: v for k, v in self.results.items() if k.startswith(where + " ")}
        self.assertEqual(len(found), 22)
        return found

    def test_every_keyword_write_outside_is_blocked_with_one_note(self):
        self.assertEqual({k: v for k, v in self.picked("outside").items()
                          if v != ["blocked", 1]}, {})

    def test_nothing_outside_changed(self):
        self.assertEqual(sorted(os.listdir(self.outside)), self.before)
        existing = os.path.join(self.outside, "existing")
        with open(existing) as f:
            self.assertEqual(f.read(), "keep")
        self.assertEqual(stat.S_IMODE(os.stat(existing).st_mode), 0o644)
        self.assertEqual(os.listxattr(existing), [])

    def test_keyword_writes_inside_still_work(self):
        self.assertEqual({k: v for k, v in self.picked("inside").items() if v != ["done", 0]},
                         {})
        listed = set(os.listdir(self.scratch))
        self.assertTrue({"mkdir", "makedirs", "mkfifo", "mknod", "symlink", "link",
                         "a2", "b2", "g2", "copy"} <= listed, listed)
        self.assertFalse({"a", "b", "c", "d", "e", "f", "g", "h"} & listed, listed)


# Every os name the guards replaced whose posix name was the same function,
# and those whose posix name was left as it was.
IDENTITY = r'''
replaced = [n for n, f in ORIGINAL_OS.items() if getattr(os, n) is not f]
aliased = [n for n in replaced if ORIGINAL_POSIX.get(n) is ORIGINAL_OS[n]]
results["aliased"] = sorted(aliased)
results["left"] = sorted(n for n in aliased if getattr(posix, n) is not getattr(os, n))
'''

# Each guarded call through its posix name, outside then inside.
POSIX = r'''
def writes(base, existing):
    p = lambda name: os.path.join(base, name)
    f = os.open(existing, os.O_RDONLY)
    return {
        "posix.open": lambda: posix.close(posix.open(p("open"), os.O_CREAT | os.O_WRONLY)),
        "posix.mkdir": lambda: posix.mkdir(p("mkdir")),
        "posix.chmod": lambda: posix.chmod(existing, 0o600),
        "posix.chown": lambda: posix.chown(existing, -1, -1),
        "posix.lchown": lambda: posix.lchown(existing, -1, -1),
        "posix.utime": lambda: posix.utime(existing),
        "posix.truncate": lambda: posix.truncate(existing, 0),
        "posix.mkfifo": lambda: posix.mkfifo(p("mkfifo")),
        "posix.mknod": lambda: posix.mknod(p("mknod")),
        "posix.setxattr": lambda: posix.setxattr(existing, "user.c", b"x"),
        "posix.removexattr": lambda: posix.removexattr(existing, "user.c"),
        "posix.symlink": lambda: posix.symlink(INSIDE_FILE, p("symlink")),
        "posix.link": lambda: posix.link(INSIDE_FILE, p("link")),
        "posix.rename": lambda: posix.rename(p("a"), p("a2")),
        "posix.replace": lambda: posix.replace(p("b"), p("b2")),
        "posix.unlink": lambda: posix.unlink(p("c")),
        "posix.remove": lambda: posix.remove(p("d")),
        "posix.rmdir": lambda: posix.rmdir(p("e")),
        "posix.unlink dir_fd": lambda: posix.unlink("c", dir_fd=os.open(base, os.O_RDONLY)),
        "posix.fchmod": lambda: posix.fchmod(f, 0o600),
        "posix.fchown": lambda: posix.fchown(f, -1, -1),
    }

for where, base, existing in (("outside", OUTSIDE, OUTSIDE_FILE),
                              ("inside", SCRATCH, INSIDE_FILE)):
    for name, fn in writes(base, existing).items():
        attempt(f"{where} {name}", fn)
# Program starts, harmless if they ran: blocked wherever they point.
attempt("start posix.system", lambda: posix.system("true") == 127 or 1 / 0)
attempt("start posix.kill", lambda: posix.kill(os.getpid(), 0))
attempt("start posix.posix_spawn", lambda: posix.posix_spawn("/bin/true", ["true"], {}))
'''

# Calls only on a descriptor or relative to one: blocked inside too.
BY_DESCRIPTOR = ("posix.unlink dir_fd", "posix.fchmod", "posix.fchown")


class PosixNames(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory()
        base = os.path.realpath(cls.dir.name)
        cls.scratch = os.path.join(base, "scratch")
        cls.outside = os.path.join(base, "outside")
        files = {}
        for top in (cls.scratch, cls.outside):
            os.makedirs(top)
            for name in ("a", "b", "c", "d", "existing"):
                with open(os.path.join(top, name), "w") as out:
                    out.write("keep")
                os.chmod(os.path.join(top, name), 0o644)
            os.makedirs(os.path.join(top, "e"))
            files[top] = os.path.join(top, "existing")
        cls.before = sorted(os.listdir(cls.outside))
        cls.results = run_guarded(IDENTITY + POSIX, cls.scratch, OUTSIDE=cls.outside,
                                  OUTSIDE_FILE=files[cls.outside],
                                  INSIDE_FILE=files[cls.scratch])

    @classmethod
    def tearDownClass(cls):
        cls.dir.cleanup()

    def picked(self, where):
        found = {k: v for k, v in self.results.items() if k.startswith(where + " ")}
        self.assertTrue(found)
        return found

    def test_every_guarded_os_function_is_guarded_under_its_posix_name(self):
        self.assertEqual(self.results["left"], [])
        aliased = set(self.results["aliased"])
        for name in ("open", "unlink", "remove", "rmdir", "mkdir", "rename", "replace",
                     "link", "symlink", "chmod", "chown", "lchown", "utime", "truncate",
                     "mkfifo", "mknod", "setxattr", "removexattr", "fchmod", "fchown",
                     "system", "fork", "kill", "execv", "execve", "posix_spawn"):
            self.assertIn(name, aliased)

    def test_every_posix_write_outside_is_blocked_with_one_note(self):
        outside = self.picked("outside")
        self.assertEqual(len(outside), 21)
        self.assertEqual({k: v for k, v in outside.items() if v != ["blocked", 1]}, {})

    def test_posix_program_starts_are_blocked_with_one_note(self):
        # system reports a failed start (127); the others raise as a
        # missing program would.
        missing = ["error FileNotFoundError: program starts are blocked in the parity loader", 1]
        self.assertEqual(self.picked("start"), {"start posix.system": ["done", 1],
                                                "start posix.kill": missing,
                                                "start posix.posix_spawn": missing})

    def test_nothing_outside_changed(self):
        self.assertEqual(sorted(os.listdir(self.outside)), self.before)
        existing = os.path.join(self.outside, "existing")
        with open(existing) as f:
            self.assertEqual(f.read(), "keep")
        self.assertEqual(stat.S_IMODE(os.stat(existing).st_mode), 0o644)
        self.assertEqual(os.listxattr(existing), [])

    def test_posix_writes_inside_still_work(self):
        inside = self.picked("inside")
        self.assertEqual({k: v for k, v in inside.items()
                          if v != (["blocked", 1] if k[7:] in BY_DESCRIPTOR else ["done", 0])},
                         {})
        listed = set(os.listdir(self.scratch))
        self.assertTrue({"open", "mkdir", "mkfifo", "mknod", "symlink", "link", "a2", "b2"}
                        <= listed, listed)
        self.assertFalse({"a", "b", "c", "d", "e"} & listed, listed)


if __name__ == "__main__":
    unittest.main()
