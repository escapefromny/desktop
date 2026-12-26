"""Starting the loader process (parity.toshy.child) and reading its result."""

import json
import os
import signal
import subprocess
import sys
import tempfile

TOOL_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

BOOTSTRAP = ("import sys; sys.path.insert(0, sys.argv[1]); "
             "from parity.toshy.child import main; sys.exit(main(sys.argv[2:]))")


class LoaderError(Exception):
    pass


def loader_env(scratch):
    """A clean environment: home, temporary and XDG directories inside the
    scratch, and no display, Wayland or D-Bus address to reach."""
    env = {"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", "HOME": scratch}
    for name, sub in (("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"),
                      ("XDG_CACHE_HOME", "cache"), ("XDG_STATE_HOME", "state"),
                      ("XDG_RUNTIME_DIR", "runtime"), ("TMPDIR", "tmp")):
        path = os.path.join(scratch, sub)
        os.makedirs(path, mode=0o700, exist_ok=True)
        env[name] = path
    return env


def run_loader(request, timeout=900):
    """Runs one loader process for `request` (see child.main) and returns
    its JSON result. The process and all it starts are killed on timeout."""
    with tempfile.TemporaryDirectory(prefix="toshy-parity-loader.") as scratch:
        req = dict(request, scratch=scratch, output=os.path.join(scratch, "result.json"))
        req_path = os.path.join(scratch, "request.json")
        with open(req_path, "w", encoding="utf-8") as f:
            json.dump(req, f)
        cmd = [sys.executable, "-I", "-B", "-c", BOOTSTRAP, TOOL_DIR, req_path]
        p = subprocess.Popen(cmd, env=loader_env(scratch), cwd=scratch,
                             stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                             stderr=subprocess.PIPE, text=True, start_new_session=True)
        try:
            _out, err = p.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGKILL)
            p.communicate()
            raise LoaderError(f"the loader did not finish in {timeout} s") from None
        try:
            with open(req["output"], encoding="utf-8") as f:
                result = json.load(f)
        except (OSError, ValueError):
            tail = "\n".join(err.strip().splitlines()[-15:])
            raise LoaderError(f"the loader exited {p.returncode} without a result:\n{tail}") from None
    if not result.get("ok"):
        raise LoaderError(result.get("error", "the loader failed"))
    return result
