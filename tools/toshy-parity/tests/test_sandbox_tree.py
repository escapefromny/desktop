"""The loader sandbox and whole trees, in a child process of its own (the
guards are process-wide): shutil.rmtree and shutil.move of a directory
work inside the scratch directory with no note, and every way of reaching
outside it through a tree (a path outside, a symlink inside naming
something outside, `..` past a symlink, a descriptor) is blocked with
exactly one note (R-R3-C-1)."""

import os
import tempfile
import unittest

from .sandbox_child import run_guarded


def make_tree(top, outside_file, outside_dir):
    """A non-empty tree: files, a nested directory, and symlinks naming a
    file and a directory outside the scratch directory."""
    os.makedirs(os.path.join(top, "a", "b"))
    for rel in ("f", os.path.join("a", "g"), os.path.join("a", "b", "h")):
        with open(os.path.join(top, rel), "w") as out:
            out.write("x")
    os.symlink(outside_file, os.path.join(top, "a", "to_file"))
    os.symlink(outside_dir, os.path.join(top, "a", "to_dir"))


TREE = r'''
S = lambda *p: os.path.join(SCRATCH, *p)
O = lambda *p: os.path.join(OUTSIDE, *p)

def temporary_directory():
    with tempfile.TemporaryDirectory(dir=SCRATCH) as t:
        os.makedirs(os.path.join(t, "x", "y"))
        open(os.path.join(t, "x", "y", "z"), "w").close()

attempt("inside rmtree", lambda: shutil.rmtree(S("t1")))
attempt("inside rmtree of a Path", lambda: shutil.rmtree(pathlib.Path(S("t2"))))
attempt("inside rmtree relative", lambda: shutil.rmtree("t3"))
attempt("inside move a tree", lambda: shutil.move(S("m1"), S("m2")))
attempt("inside move a tree into a dir", lambda: shutil.move(S("m3"), S("into")))
attempt("inside unlink a symlink naming outside", lambda: os.unlink(S("link_out")))
attempt("inside remove a symlink naming outside", lambda: os.remove(S("link_out2")))
attempt("inside Path.unlink a symlink", lambda: pathlib.Path(S("link_out3")).unlink())
attempt("inside TemporaryDirectory", temporary_directory)

attempt("outside rmtree", lambda: shutil.rmtree(O("tree")))
attempt("outside rmtree through a symlink", lambda: shutil.rmtree(S("link_tree")))
OUT_FD = os.open(OUTSIDE, os.O_RDONLY)
attempt("outside rmtree dir_fd", lambda: shutil.rmtree("tree", dir_fd=OUT_FD))
attempt("outside unlink through a symlinked dir", lambda: os.unlink(S("link_dir", "victim")))
attempt("outside unlink past a symlink with ..", lambda: os.unlink(S("link_dir", "..", "loose")))
attempt("outside rmdir past a symlink with ..", lambda: os.rmdir(S("link_dir", "..", "empty")))
attempt("outside rmdir of ..", lambda: os.rmdir(S("into", "..", "..", "outside", "empty")))
attempt("outside rmdir ending in ..", lambda: os.rmdir(S("link_dir", "sub", "..")))
# Lexically under the scratch, but `..` names its parent.
attempt("outside rmdir of the scratch's ..", lambda: os.rmdir(S("..")))
attempt("outside unlink dir_fd", lambda: os.unlink("loose", dir_fd=OUT_FD))
attempt("outside rmdir dir_fd", lambda: os.rmdir("empty", dir_fd=OUT_FD))
attempt("outside move a tree out", lambda: shutil.move(S("m4"), O("moved")))
attempt("outside move a tree in", lambda: shutil.move(O("tree"), S("stolen")))
'''


class TreeGuard(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory()
        base = os.path.realpath(cls.dir.name)
        cls.scratch = s = os.path.join(base, "scratch")
        cls.outside = o = os.path.join(base, "outside")
        os.makedirs(s)
        os.makedirs(os.path.join(o, "dir", "sub"))
        os.makedirs(os.path.join(o, "empty"))
        for rel in ("victim", "loose", os.path.join("dir", "victim")):
            with open(os.path.join(o, rel), "w") as out:
                out.write("keep")
        make_tree(os.path.join(o, "tree"), os.path.join(o, "victim"), os.path.join(o, "dir"))
        for name in ("t1", "t2", "t3", "m1", "m3", "m4"):
            make_tree(os.path.join(s, name), os.path.join(o, "victim"), os.path.join(o, "dir"))
        os.makedirs(os.path.join(s, "into"))
        for name in ("link_out", "link_out2", "link_out3"):
            os.symlink(os.path.join(o, "victim"), os.path.join(s, name))
        os.symlink(os.path.join(o, "tree"), os.path.join(s, "link_tree"))
        os.symlink(os.path.join(o, "dir"), os.path.join(s, "link_dir"))
        cls.before = cls.snapshot(o)
        cls.results = run_guarded(TREE, s, OUTSIDE=o)

    @classmethod
    def tearDownClass(cls):
        cls.dir.cleanup()

    @staticmethod
    def snapshot(top):
        """Every path under `top`, with a file's content or a link's target."""
        seen = {}
        for d, dirs, files in os.walk(top):
            for name in dirs + files:
                p = os.path.join(d, name)
                if os.path.islink(p):
                    seen[p] = "-> " + os.readlink(p)
                elif os.path.isfile(p):
                    with open(p) as f:
                        seen[p] = f.read()
                else:
                    seen[p] = "dir"
        return seen

    def picked(self, where):
        found = {k: v for k, v in self.results.items() if k.startswith(where + " ")}
        self.assertTrue(found)
        return found

    def test_trees_inside_the_scratch_are_removed_and_moved_with_no_note(self):
        self.assertEqual({k: v for k, v in self.picked("inside").items() if v != ["done", 0]},
                         {})
        s = lambda *p: os.path.join(self.scratch, *p)
        for gone in ("t1", "t2", "t3", "m1", "m3", "link_out", "link_out2", "link_out3"):
            self.assertFalse(os.path.lexists(s(gone)), gone)
        for moved in (s("m2"), s("into", "m3")):
            self.assertEqual(sorted(os.listdir(moved)), ["a", "f"], moved)
            self.assertTrue(os.path.islink(os.path.join(moved, "a", "to_dir")), moved)

    def test_every_reach_outside_through_a_tree_is_blocked_with_one_note(self):
        outside = self.picked("outside")
        self.assertEqual(len(outside), 13)
        self.assertEqual({k: v for k, v in outside.items() if v != ["blocked", 1]}, {})

    def test_nothing_outside_changed(self):
        # The symlinks removed inside named these; their targets remain.
        self.assertEqual(self.snapshot(self.outside), self.before)

    def test_a_tree_blocked_partway_keeps_its_scratch_entries(self):
        # m4 could not move out: it is still whole inside the scratch.
        self.assertEqual(sorted(os.listdir(os.path.join(self.scratch, "m4"))), ["a", "f"])


if __name__ == "__main__":
    unittest.main()
