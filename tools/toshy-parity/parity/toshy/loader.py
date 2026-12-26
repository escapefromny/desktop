"""Loading a reference config with stubbed context, in the loader process.

`load` must run after sandbox.install: it executes the config.
"""

import ast
import builtins
import contextlib
import importlib
import os
import shutil
import sys
from dataclasses import dataclass

from . import api as A
from . import stubs


class LoadError(Exception):
    pass


@dataclass
class Loaded:
    g: dict                 # the config's globals after it ran
    rules: list
    match_calls: list       # every context-matching call, in order
    tree: ast.AST           # the config's syntax tree


def _star_import(tree):
    for node in tree.body:
        if isinstance(node, ast.ImportFrom) and node.level == 0 \
                and any(a.name == "*" for a in node.names):
            return node.module
    raise LoadError("the config has no `from <api> import *` line naming its config API")


def _model_module(api_name, api_tree, wanted):
    """The module the API imports `wanted` from, as an absolute name."""
    package = api_name.rsplit(".", 1)[0] if "." in api_name else ""
    for node in api_tree.body:
        if isinstance(node, ast.ImportFrom) and any(a.name == wanted for a in node.names):
            if node.level == 0:
                return node.module
            base = package.split(".")[: len(package.split(".")) - (node.level - 1)]
            return ".".join(base + ([node.module] if node.module else []))
    raise LoadError(f"the config API does not import {wanted}")


def load(ref_root, source_file, scratch):
    """Runs the config at `source_file` with every outside import stubbed
    from the sources under `ref_root`. The config runs from a copy in
    `scratch`, so a path it derives from its own location lands there."""
    with open(source_file, encoding="utf-8") as f:
        source = f.read()
    tree = ast.parse(source, source_file)
    api_name = _star_import(tree)
    finder = stubs.Finder(ref_root)
    api_path = finder._source_path(api_name)
    if api_path is None:
        raise LoadError(f"{api_name} is not under {ref_root}")
    with open(api_path, encoding="utf-8") as f:
        api_source = f.read()
    api_tree = ast.parse(api_source, api_path)
    keys_module = _model_module(api_name, api_tree, "Key")
    mods_module = _model_module(api_name, api_tree, "Modifier")
    finder.real = {keys_module, mods_module}
    stubs.install(finder)
    key_module = importlib.import_module(keys_module)
    modifier_module = importlib.import_module(mods_module)
    stand_in = A.Api(api_source, key_module, modifier_module)
    finder.provided[api_name] = stand_in.build()

    copy = os.path.join(scratch, "config.py")
    shutil.copyfile(source_file, copy)
    code = compile(source, copy, "exec")
    g = {"__name__": "parity_config", "__file__": copy, "__builtins__": builtins}
    # The config looks up its own path in the globals of whoever ran it.
    boot = {"__config__": copy, "__builtins__": builtins, "code": code, "g": g}
    with contextlib.redirect_stdout(sys.stderr):
        try:
            exec("exec(code, g)", boot)
        except SystemExit as e:
            raise LoadError(f"the config exited ({e.code})") from None
        except Exception as e:
            line = _config_line(e, copy)
            raise LoadError(f"the config raised {type(e).__name__}: {e}{line}") from None
    return Loaded(g, stand_in.rules, list(A.MatchRecord.calls), tree)


def _config_line(exc, path):
    tb = exc.__traceback__
    where = ""
    while tb is not None:
        if tb.tb_frame.f_code.co_filename == path:
            where = f" (config line {tb.tb_lineno})"
        tb = tb.tb_next
    return where
