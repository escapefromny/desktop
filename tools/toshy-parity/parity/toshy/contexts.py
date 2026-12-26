"""The contexts a loaded config defines: apps from the window patterns its
conditions match on, and desktop, distro and desktop-version values from
the comparisons it makes (the globals keys-defaults.md names).
"""

import ast
import re

from . import regex_samples

GENERIC_APP = "parity-generic-app"

# The config's environment globals, as keys-defaults.md names them, and
# the `cabbie test` flag each one maps to.
ENV_GLOBALS = {"DESKTOP_ENV": "desktop", "DISTRO_ID": "distro", "DE_MAJ_VER": "desktop_version"}

MAX_TITLES = 3


def _patterns(call):
    yield call
    for d in call.get("lst") or ():
        yield d


def apps(match_calls):
    """(wm_class, title) pairs to test, the generic app first, in the
    order the config first matches on them."""
    out, seen = [(GENERIC_APP, "")], {(GENERIC_APP, "")}

    def add(app, title):
        key = (app.casefold(), title)
        if key not in seen:
            seen.add(key)
            out.append((app, title))

    for call in match_calls:
        for c in _patterns(call):
            clas = c.get("clas")
            if not isinstance(clas, str):
                continue
            flags = 0 if c.get("cse") else re.I
            name = c.get("name")
            titles = regex_samples.samples(name, flags)[:MAX_TITLES] if isinstance(name, str) else []
            for app in regex_samples.samples(clas, flags):
                add(app, "")
                for t in titles:
                    add(app, t)
    return out


def _names_in(node):
    return {n.id for n in ast.walk(node) if isinstance(n, ast.Name)}


def _constants(node):
    if isinstance(node, ast.Constant) and isinstance(node.value, (str, int)) \
            and not isinstance(node.value, bool):
        return [node.value]
    if isinstance(node, (ast.List, ast.Tuple, ast.Set)):
        return [v for e in node.elts for v in _constants(e)]
    return []


def env_values(tree):
    """cabbie flag -> sorted distinct values the config compares the
    matching environment global with."""
    found = {flag: set() for flag in ENV_GLOBALS.values()}
    for node in ast.walk(tree):
        if not isinstance(node, ast.Compare):
            continue
        sides = [node.left] + list(node.comparators)
        for i, side in enumerate(sides):
            for name in _names_in(side) & set(ENV_GLOBALS):
                for j, other in enumerate(sides):
                    if j != i:
                        found[ENV_GLOBALS[name]].update(str(v).casefold() for v in _constants(other))
    versions = set()
    for v in found["desktop_version"]:
        if v.isdigit():
            versions.update({str(int(v) - 1), str(int(v))} if int(v) > 0 else {v})
    found["desktop_version"] = versions
    return {k: sorted(v, key=lambda s: (len(s), s)) for k, v in found.items()}


def env_variants(values):
    """The environments to load the config under: none, each desktop, each
    distro, and each desktop with each desktop version."""
    variants = [{}]
    variants += [{"desktop": d} for d in values.get("desktop", ())]
    variants += [{"distro": d} for d in values.get("distro", ())]
    variants += [{"desktop": d, "desktop_version": v}
                 for d in values.get("desktop", ()) for v in values.get("desktop_version", ())]
    return variants
