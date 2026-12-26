"""Process-wide guards for the loader process.

The loader runs the reference config, which was written to drive a live
desktop. These guards are a best-effort net against that config, or
something it imports, accidentally writing files, starting programs or
connecting to the desktop while it is loaded. They are not a security
boundary: the config is the user's own and is trusted, and guards
installed by Python code in the same process cannot be complete. A call
they do not wrap, a reference taken before they were installed, or code
that reaches the C library directly (through `ctypes`, for example) is not
stopped.

What is guarded: program starts, socket connects, binds and datagram
sends to an address (so no D-Bus and no display), database opens, thread
starts, and writes outside the loader's own scratch directory. A blocked
attempt adds a note to BLOCKED, for the report.

Program starts are refused in subprocess, in os (system, popen, fork,
forkpty, kill, killpg and the exec, spawn and posix_spawn families), in
`_posixsubprocess.fork_exec`, which subprocess and multiprocessing call,
and in multiprocessing's `spawnv_passfds`, so no multiprocessing context
starts an interpreter. `socket.socket`'s connect, connect_ex, bind,
sendto and sendmsg are refused; a `socketpair` still works.

Writes are guarded where the standard library opens files for writing:
`open` (also `io.open` and `_io.open`, which pathlib's `write_text`,
`write_bytes` and `open` use), `FileIO`, and `os.open` with any write,
create, truncate or append flag (which `Path.touch` and `tempfile` use).
Every path argument, by position or by keyword, is checked in these os
functions, where the platform has them: mkdir, makedirs, mkfifo, mknod,
remove, unlink, rmdir, removedirs, rename, replace, link, symlink, chmod,
lchmod, chown, lchown, chflags, lchflags, utime, truncate, setxattr and
removexattr; pathlib's mkdir, unlink, rename, symlink_to and the like call
them. So are the destination of shutil's copy, copy2, copyfile and
copytree, both paths of shutil.move and the path of shutil.rmtree, which
walks the tree by path so that each removal in it is checked too. unlink,
remove and rmdir check the directory the entry is in, not what a symlink
entry names. A call given a descriptor instead of a path, or a path
relative to one (`dir_fd`, `src_dir_fd`, `dst_dir_fd`), cannot be checked
and is blocked wherever it points, as are fchmod and fchown. Each guarded
os function, the program starts included, is also replaced under its
`posix` name where that is the same function (`posix.open`,
`posix.unlink`, `posix.system` and so on).

The parent also starts the loader with HOME, TMPDIR and the XDG
directories pointed at that scratch directory and without DISPLAY,
WAYLAND_DISPLAY or a D-Bus address.
"""

import _io
import _posixsubprocess
import atexit
import builtins
import io
import multiprocessing.util
import os
import posix
import re
import shutil
import signal
import socket
import sqlite3
import subprocess
import threading
import time

BLOCKED = []        # a note for each blocked attempt, for the report


def _note(what):
    BLOCKED.append(_OBJECT_ADDR.sub("", what))


# Object reprs carry addresses, which would make each note unique.
_OBJECT_ADDR = re.compile(r" object at 0x[0-9a-f]+")


def _under(path, root, follow=True):
    """Whether `path` is `root` or below it. With `follow` false the last
    component is not resolved: unlink, remove and rmdir act on the entry
    itself, so a symlink inside `root` that names something outside it may
    still be removed."""
    try:
        path = os.fsdecode(os.fspath(path))
    except TypeError:
        return False
    head, tail = os.path.split(path)
    if follow or tail in ("", ".", ".."):
        path = os.path.realpath(path)
    else:
        path = os.path.join(os.path.realpath(head or os.curdir), tail)
    return path == root or path.startswith(root + os.sep)


def _replace_os(name, guarded):
    """Puts `guarded` in place of os.`name`, and of posix.`name` too where
    that is the same function: os takes most of its functions from posix,
    so code calling posix.`name` would otherwise reach the original."""
    original = getattr(os, name)
    setattr(os, name, guarded)
    if getattr(posix, name, None) is original:
        setattr(posix, name, guarded)


def install(scratch):
    """Installs every guard. `scratch` is the only directory that may be
    written to."""
    root = os.path.realpath(scratch)

    def no_program(*args, **kwargs):
        _note(f"program start: {args[0] if args else kwargs.get('args')!r}")
        raise FileNotFoundError("program starts are blocked in the parity loader")

    class NoPopen:
        def __init__(self, *args, **kwargs):
            no_program(*args, **kwargs)

    subprocess.Popen = NoPopen
    for name in ("run", "call", "check_call", "check_output"):
        setattr(subprocess, name, no_program)
    subprocess.getoutput = lambda *a, **k: (_note("program start: getoutput"), "")[1]
    subprocess.getstatusoutput = lambda *a, **k: (_note("program start: getstatusoutput"), (127, ""))[1]
    _replace_os("system", lambda *a, **k: (_note(f"program start: {a!r}"), 127)[1])
    for name in ("popen", "fork", "forkpty", "kill", "killpg") + tuple(
            n for n in dir(os) if n.startswith(("exec", "spawn", "posix_spawn"))):
        if hasattr(os, name):
            _replace_os(name, no_program)
    # The C call under subprocess and multiprocessing: multiprocessing's
    # spawn and forkserver contexts and its resource tracker start a new
    # interpreter through spawnv_passfds, which calls it, and that
    # interpreter would run without these guards. subprocess keeps its own
    # reference.
    _posixsubprocess.fork_exec = no_program
    if hasattr(subprocess, "_fork_exec"):
        subprocess._fork_exec = no_program
    multiprocessing.util.spawnv_passfds = no_program
    shutil.which = lambda *a, **k: None

    def no_socket(what):
        def blocked(self, *args, **kwargs):
            _note(f"socket {what}")
            raise PermissionError("sockets are blocked in the parity loader")
        return blocked

    socket.socket.connect = socket.socket.connect_ex = socket.socket.bind = no_socket("connect")
    # A datagram socket reaches an address without connecting.
    socket.socket.sendto = no_socket("sendto")
    socket.socket.sendmsg = no_socket("sendmsg")

    def no_db(*args, **kwargs):
        _note(f"database open: {args[0] if args else ''!r}")
        raise sqlite3.OperationalError("databases are blocked in the parity loader")

    sqlite3.connect = no_db
    threading.Thread.start = lambda self: _note("thread start")
    time.sleep = lambda seconds: None
    signal.signal = lambda *a, **k: None
    atexit.register = lambda f, *a, **k: f

    def check_write(file, mode):
        # A descriptor was opened through os.open, which is guarded.
        if _writes(mode) and not isinstance(file, int) and not _under(file, root):
            _note(f"write: {file!r}")
            raise PermissionError(f"writing {file!r} is blocked in the parity loader")

    real_open = io.open

    def guarded_open(file, mode="r", *args, **kwargs):
        check_write(file, mode)
        return real_open(file, mode, *args, **kwargs)

    builtins.open = io.open = _io.open = guarded_open

    class GuardedFileIO(_io.FileIO):
        def __init__(self, file, mode="r", *args, **kwargs):
            check_write(file, mode)
            super().__init__(file, mode, *args, **kwargs)

    io.FileIO = _io.FileIO = GuardedFileIO

    real_os_open = os.open
    write_flags = os.O_WRONLY | os.O_RDWR | os.O_CREAT | os.O_TRUNC | os.O_APPEND

    def guarded_os_open(path, flags, mode=0o777, *, dir_fd=None):
        if flags & write_flags:
            if dir_fd is not None:
                _note(f"write: {path!r} relative to a descriptor")
                raise PermissionError("descriptor-relative writes are blocked in the parity loader")
            if not _under(path, root):
                _note(f"write: {path!r}")
                raise PermissionError(f"writing {path!r} is blocked in the parity loader")
        return real_os_open(path, flags, mode, dir_fd=dir_fd)

    _replace_os("open", guarded_os_open)

    def guard_path(fn, names=("path",), follow=True):
        """`fn` with each of its path parameters `names` checked, whether
        passed by position or by keyword."""
        def guarded(*args, **kwargs):
            paths = [args[i] if i < len(args) else kwargs.get(n) for i, n in enumerate(names)]
            paths = [p for p in paths if p is not None]
            if any(kwargs.get(k) is not None for k in ("dir_fd", "src_dir_fd", "dst_dir_fd")):
                _note(f"{fn.__name__}: {tuple(paths)!r} relative to a descriptor")
                raise PermissionError(f"descriptor-relative {fn.__name__} is blocked in the parity loader")
            for p in paths:
                if isinstance(p, int):
                    _note(f"{fn.__name__}: descriptor {p}")
                    raise PermissionError(f"{fn.__name__} on a descriptor is blocked in the parity loader")
                if not _under(p, root, follow):
                    _note(f"{fn.__name__}: {p!r}")
                    raise PermissionError(f"{fn.__name__} outside the loader scratch is blocked")
            return fn(*args, **kwargs)
        guarded.__name__ = fn.__name__
        return guarded

    for name in ("makedirs", "removedirs"):
        _replace_os(name, guard_path(getattr(os, name), names=("name",)))
    for name in ("mkdir", "chmod", "lchmod", "chown", "lchown", "chflags", "lchflags", "utime",
                 "truncate", "mkfifo", "mknod", "setxattr", "removexattr"):
        if hasattr(os, name):
            _replace_os(name, guard_path(getattr(os, name)))
    for name in ("remove", "unlink", "rmdir"):
        _replace_os(name, guard_path(getattr(os, name), follow=False))
    for name in ("rename", "replace", "link", "symlink"):
        _replace_os(name, guard_path(getattr(os, name), names=("src", "dst")))

    def no_descriptor(fn):
        def blocked(fd, *args, **kwargs):
            _note(f"{fn.__name__}: descriptor {fd}")
            raise PermissionError(f"{fn.__name__} is blocked in the parity loader")
        blocked.__name__ = fn.__name__
        return blocked

    for name in ("fchmod", "fchown"):
        if hasattr(os, name):
            _replace_os(name, no_descriptor(getattr(os, name)))
    # rmtree's descriptor-based walk (chosen when shutil is imported, on
    # Linux) removes each entry relative to a directory descriptor, which
    # the guards refuse. The path-based walk calls os.scandir, os.unlink
    # and os.rmdir by path, so each removal is checked like any other.
    shutil._use_fd_functions = False
    if hasattr(shutil, "_rmtree_impl"):
        shutil._rmtree_impl = shutil._rmtree_unsafe
    shutil.rmtree = guard_path(shutil.rmtree)
    shutil.move = guard_path(shutil.move, names=("src", "dst"))
    for name in ("copy", "copy2", "copyfile", "copytree"):
        setattr(shutil, name, _dest_only(getattr(shutil, name), root))


def _writes(mode):
    return any(c in mode for c in "wax+")


def _dest_only(fn, root):
    """Copying may read from anywhere; only the destination is checked."""
    def f(src, dst, *args, **kwargs):
        if not _under(dst, root):
            _note(f"copy to {dst!r}")
            raise PermissionError("copying outside the loader scratch is blocked")
        return fn(src, dst, *args, **kwargs)
    f.__name__ = fn.__name__
    return f
