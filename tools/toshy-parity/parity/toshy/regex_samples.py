"""Example strings for a regular expression: one per alternative.

Used to turn the window-class and title patterns a config matches on into
concrete apps to test. Each alternative yields its shortest literal
reading (optional parts left out, `.` as nothing when it may repeat zero
times, a class as its first member); a sample is kept only if the pattern
really matches it.
"""

import re

try:
    from re import _parser as sre_parse, _constants as sre_c
except ImportError:             # Python before 3.11
    import sre_parse
    import sre_constants as sre_c

MAX_SAMPLES = 200


def _first_in(items):
    for op, av in items:
        if op is sre_c.LITERAL:
            return chr(av)
        if op is sre_c.RANGE:
            return chr(av[0])
        if op is sre_c.CATEGORY:
            if av is sre_c.CATEGORY_DIGIT:
                return "0"
            if av is sre_c.CATEGORY_SPACE:
                return " "
            return "a"
    return None


def _expand(items):
    """All readings of a parsed sequence, as a list of strings."""
    results = [""]
    for op, av in items:
        if op is sre_c.LITERAL:
            options = [chr(av)]
        elif op is sre_c.NOT_LITERAL:
            options = ["x" if av != ord("x") else "y"]
        elif op is sre_c.ANY:
            options = ["x"]
        elif op is sre_c.IN:
            ch = _first_in(av)
            if ch is None:
                return []
            options = [ch]
        elif op is sre_c.BRANCH:
            options = []
            for branch in av[1]:
                options.extend(_expand(branch))
        elif op is sre_c.SUBPATTERN:
            options = _expand(av[-1])
        elif op in (sre_c.MAX_REPEAT, sre_c.MIN_REPEAT):
            low, _high, sub = av
            if low == 0:
                options = [""]
            else:
                options = [s * low for s in _expand(sub)]
        elif op in (sre_c.AT, sre_c.ASSERT, sre_c.ASSERT_NOT):
            options = [""]
        else:
            return []
        results = [r + o for r in results for o in options][:MAX_SAMPLES]
        if not results:
            return []
    return results


def samples(pattern, flags=re.I):
    """Distinct strings that `pattern` matches (by re.search), one or more
    per alternative, in pattern order; empty when none can be made."""
    try:
        compiled = re.compile(pattern, flags)
        parsed = sre_parse.parse(pattern, flags)
    except re.error:
        return []
    out, seen = [], set()
    for s in _expand(list(parsed)):
        key = s.casefold() if flags & re.I else s
        if s and key not in seen and compiled.search(s):
            seen.add(key)
            out.append(s)
    return out
