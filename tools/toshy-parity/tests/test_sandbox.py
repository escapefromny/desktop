"""The loader sandbox's write guard, in a child process of its own (the
guards are process-wide): every way the standard library writes a file
is blocked outside the scratch directory and allowed inside it, a write
relative to a descriptor is blocked wherever it points, and reading stays
allowed everywhere."""

import json
import os
import stat
import subprocess
import sys
import tempfile
import unittest

TOOL = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

CHILD = r'''
import _io, io, json, os, pathlib, posix, sys
sys.path.insert(0, TOOL)
from parity.toshy import sandbox
sandbox.install(SCRATCH)

W = os.O_WRONLY
results = {}

def attempt(name, fn):
    try:
        fn()
        results[name] = "done"
    except PermissionError:
        results[name] = "blocked"
    except Exception as e:
        results[name] = f"error {type(e).__name__}: {e}"

def close(fd):
    os.close(fd)

def writes(base, existing):
    p = lambda name: os.path.join(base, name)
    d = os.open(base, os.O_RDONLY)
    f = os.open(existing, os.O_RDONLY)
    rel = os.path.basename(existing)
    optional = {
        "os.lchmod": lambda: os.lchmod(existing, 0o600),
        "os.chflags": lambda: os.chflags(existing, 0),
        "os.lchflags": lambda: os.lchflags(existing, 0),
    }
    return {
        **{k: v for k, v in optional.items() if hasattr(os, k[3:])},
        "open": lambda: open(p("open"), "w").close(),
        "open append": lambda: open(existing, "a").close(),
        "io.open": lambda: io.open(p("io.open"), "w").close(),
        "_io.open": lambda: _io.open(p("_io.open"), "wb").close(),
        "io.FileIO": lambda: io.FileIO(p("FileIO"), "w").close(),
        "_io.FileIO": lambda: _io.FileIO(p("_FileIO"), "x").close(),
        "os.open create": lambda: close(os.open(p("os.open"), os.O_CREAT | W)),
        "os.open write": lambda: close(os.open(existing, W)),
        "os.open read-write": lambda: close(os.open(existing, os.O_RDWR)),
        "os.open append": lambda: close(os.open(existing, os.O_APPEND | W)),
        "os.open truncate": lambda: close(os.open(existing, os.O_RDONLY | os.O_TRUNC)),
        "posix.open create": lambda: close(posix.open(p("posix.open"), os.O_CREAT | W)),
        "os.open dir_fd": lambda: close(os.open("rel", os.O_CREAT | W, dir_fd=d)),
        "Path.write_text": lambda: pathlib.Path(p("write_text")).write_text("x"),
        "Path.write_bytes": lambda: pathlib.Path(p("write_bytes")).write_bytes(b"x"),
        "Path.touch": lambda: pathlib.Path(p("touch")).touch(),
        "Path.open": lambda: pathlib.Path(p("Path.open")).open("w").close(),
        "Path.mkdir": lambda: pathlib.Path(p("mkdir")).mkdir(),
        # The created path is the second argument.
        "os.symlink": lambda: os.symlink(INSIDE_FILE, p("symlink")),
        "os.link": lambda: os.link(INSIDE_FILE, p("link")),
        "Path.symlink_to": lambda: pathlib.Path(p("symlink_to")).symlink_to(INSIDE_FILE),
        "os.mknod": lambda: os.mknod(p("mknod")),
        "os.setxattr": lambda: os.setxattr(existing, "user.cabbie", b"x"),
        "os.removexattr": lambda: os.removexattr(existing, "user.cabbie"),
        "os.lchown": lambda: os.lchown(existing, -1, -1),
        "os.chmod": lambda: os.chmod(existing, 0o600),
        # Descriptor-relative or by descriptor: blocked wherever it points.
        "os.unlink dir_fd": lambda: os.unlink(rel, dir_fd=d),
        "os.mkdir dir_fd": lambda: os.mkdir("mkdir_fd", dir_fd=d),
        "os.rename src_dir_fd": lambda: os.rename(rel, p("renamed"), src_dir_fd=d),
        "os.rename dst_dir_fd": lambda: os.rename(existing, "renamed", dst_dir_fd=d),
        "os.utime dir_fd": lambda: os.utime(rel, dir_fd=d),
        "os.chmod fd": lambda: os.chmod(f, 0o600),
        "os.fchmod": lambda: os.fchmod(f, 0o600),
        "os.fchown": lambda: os.fchown(f, -1, -1),
    }

def reads(existing):
    return {
        "read open": lambda: open(existing).read(),
        "read io.FileIO": lambda: io.FileIO(existing).read(),
        "read os.open": lambda: close(os.open(existing, os.O_RDONLY)),
        "read Path.read_text": lambda: pathlib.Path(existing).read_text(),
    }

for where, base, existing in (("outside", OUTSIDE, OUTSIDE_FILE),
                              ("inside", SCRATCH, INSIDE_FILE)):
    for name, fn in writes(base, existing).items():
        attempt(f"{where} {name}", fn)
    for name, fn in reads(existing).items():
        attempt(f"{where} {name}", fn)
print(json.dumps({"results": results, "blocked": sandbox.BLOCKED}))
'''


class WriteGuard(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory()
        base = os.path.realpath(cls.dir.name)
        cls.scratch = os.path.join(base, "scratch")
        cls.outside = os.path.join(base, "outside")
        os.makedirs(cls.scratch)
        os.makedirs(cls.outside)
        cls.outside_file = os.path.join(cls.outside, "existing")
        inside_file = os.path.join(cls.scratch, "existing")
        for f in (cls.outside_file, inside_file):
            with open(f, "w") as out:
                out.write("keep")
            os.chmod(f, 0o644)
        cls.outside_mode = 0o644
        names = dict(TOOL=TOOL, SCRATCH=cls.scratch, OUTSIDE=cls.outside,
                     OUTSIDE_FILE=cls.outside_file, INSIDE_FILE=inside_file)
        code = "".join(f"{k} = {v!r}\n" for k, v in names.items()) + CHILD
        # In the scratch directory, as the loader runs, so a relative path
        # resolves inside it.
        run = subprocess.run([sys.executable, "-I", "-B", "-c", code], cwd=cls.scratch,
                             capture_output=True, text=True, timeout=60)
        if run.returncode != 0:
            raise AssertionError(f"child failed:\n{run.stderr}")
        cls.out = json.loads(run.stdout)
        cls.results = cls.out["results"]

    @classmethod
    def tearDownClass(cls):
        cls.dir.cleanup()

    def of(self, where, kind):
        picked = {k: v for k, v in self.results.items() if k.startswith(f"{where} ")
                  and k.startswith(f"{where} read ") == (kind == "read")}
        self.assertTrue(picked)
        return picked

    def test_every_write_outside_the_scratch_is_blocked(self):
        writes = self.of("outside", "write")
        optional = sum(hasattr(os, n) for n in ("lchmod", "chflags", "lchflags"))
        self.assertEqual(len(writes), 34 + optional)
        self.assertEqual({k: v for k, v in writes.items() if v != "blocked"}, {})

    def test_nothing_was_written_outside(self):
        self.assertEqual(os.listdir(self.outside), ["existing"])
        with open(self.outside_file) as f:
            self.assertEqual(f.read(), "keep")
        self.assertEqual(stat.S_IMODE(os.stat(self.outside_file).st_mode), self.outside_mode)
        self.assertEqual(os.listxattr(self.outside_file), [])

    def test_every_blocked_write_is_counted(self):
        notes = self.out["blocked"]
        self.assertGreaterEqual(len(notes), len(self.of("outside", "write")))
        self.assertTrue(all(self.outside in n or "descriptor" in n for n in notes), notes)

    def by_descriptor(self, name):
        return name.endswith(("dir_fd", " fd")) or name.startswith(("inside os.fch",))

    def test_writes_inside_the_scratch_still_work(self):
        self.assertEqual({k: v for k, v in self.of("inside", "write").items()
                          if v != "done" and not self.by_descriptor(k)}, {})
        for name in ("write_text", "symlink", "link", "symlink_to", "mknod", "existing"):
            self.assertTrue(os.path.lexists(os.path.join(self.scratch, name)), name)

    def test_descriptor_writes_are_blocked_inside_the_scratch_too(self):
        # A path relative to a directory descriptor, or a descriptor itself,
        # cannot be checked, so it is blocked wherever it points.
        picked = {k: v for k, v in self.of("inside", "write").items() if self.by_descriptor(k)}
        self.assertEqual(len(picked), 9, picked)
        self.assertEqual({k: v for k, v in picked.items() if v != "blocked"}, {})

    def test_reading_stays_allowed_everywhere(self):
        for where in ("outside", "inside"):
            self.assertEqual({k: v for k, v in self.of(where, "read").items() if v != "done"},
                             {})


class LoaderEnv(unittest.TestCase):
    def test_home_temp_and_xdg_dirs_are_inside_the_scratch(self):
        from parity.loader_process import loader_env
        with tempfile.TemporaryDirectory() as scratch:
            env = loader_env(scratch)
            names = ("HOME", "TMPDIR", "XDG_CONFIG_HOME", "XDG_DATA_HOME",
                     "XDG_CACHE_HOME", "XDG_STATE_HOME", "XDG_RUNTIME_DIR")
            for name in names:
                self.assertTrue(env[name] == scratch or env[name].startswith(scratch + os.sep),
                                (name, env[name]))
                self.assertTrue(os.path.isdir(env[name]), name)
            for name in ("DISPLAY", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS"):
                self.assertNotIn(name, env)


if __name__ == "__main__":
    unittest.main()
