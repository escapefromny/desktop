"""Runs code under the loader sandbox in a child process of its own (the
guards are process-wide), as the loader runs: `python3 -I -B`, in the
scratch directory."""

import json
import os
import subprocess
import sys

TOOL = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# Runs each attempt and records its outcome and how many notes it added.
PRELUDE = r'''
import json, os, pathlib, posix, shutil, sys, tempfile
sys.path.insert(0, TOOL)
from parity.toshy import sandbox
# What os and posix held before the guards, for tests that compare.
ORIGINAL_OS = {n: getattr(os, n) for n in dir(os)}
ORIGINAL_POSIX = {n: getattr(posix, n) for n in dir(posix)}
sandbox.install(SCRATCH)
results = {}

def attempt(name, fn):
    before = len(sandbox.BLOCKED)
    try:
        fn()
        status = "done"
    except PermissionError:
        status = "blocked"
    except Exception as e:
        status = f"error {type(e).__name__}: {e}"
    results[name] = [status, len(sandbox.BLOCKED) - before]
'''

EPILOGUE = r'''
print(json.dumps(results))
'''


def run_guarded(code, scratch, **names):
    """Runs `code` after installing the guards on `scratch`, as the loader
    runs (`python3 -I -B`, in the scratch directory), and returns its
    results: name -> [outcome, notes added]."""
    names = dict(TOOL=TOOL, SCRATCH=scratch, **names)
    head = "".join(f"{k} = {v!r}\n" for k, v in names.items())
    run = subprocess.run([sys.executable, "-I", "-B", "-c", head + PRELUDE + code + EPILOGUE],
                         cwd=scratch, capture_output=True, text=True, timeout=60)
    if run.returncode != 0:
        raise AssertionError(f"child failed:\n{run.stderr}")
    return json.loads(run.stdout)
