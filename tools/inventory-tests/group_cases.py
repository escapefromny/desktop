"""Cases for groups.md: for every rule of every app group, a window that
the rule matches, and the full set of app groups that window is in. A rule
with a `not_app` or `not_title` field also gets, for each, a window that
the field takes out of the rule, so the exclusion is tested too.

The sample window is built from the rule's patterns: the first `|`
alternative, with each `.*` written as `x`. Its expected groups are worked
out here from groups.md alone, so the test checks the shipped groups.toml
against the inventory rather than against itself.
"""

import re

from cases import CaseError, base_context, case


def sample(pattern):
    first = pattern.split("|")[0]
    text = first.replace(".*", "x")
    if not re.fullmatch(pattern, text, re.I):
        raise CaseError(f"no sample for pattern `{pattern}`")
    return text


def full(pattern, value):
    return re.fullmatch(pattern, value, re.I) is not None


def rule_matches(rule, app, title):
    if isinstance(rule, str):
        return full(rule, app)
    ok = True
    if "app" in rule:
        ok &= full(rule["app"], app)
    if "not_app" in rule:
        ok &= not full(rule["not_app"], app)
    if "title" in rule:
        ok &= full(rule["title"], title)
    if "not_title" in rule:
        ok &= not full(rule["not_title"], title)
    return ok


def window_for(rule):
    if isinstance(rule, str):
        return sample(rule), ""
    if "app" not in rule:
        raise CaseError(f"app rule without `app`: {rule}")
    app = sample(rule["app"])
    title = sample(rule["title"]) if "title" in rule else ""
    if not rule_matches(rule, app, title):
        raise CaseError(f"sample {app!r}/{title!r} misses its own rule {rule}")
    return app, title


def excluded_windows(rule):
    """[(suffix, app, title)]: for each `not_` field of the rule, a window
    that matches the rule's other fields and is taken out by that field."""
    if isinstance(rule, str):
        return []
    app, title = window_for(rule)
    out = []
    if "not_app" in rule:
        out.append(("not-app", sample(rule["not_app"]), title))
    if "not_title" in rule:
        out.append(("not-title", app, sample(rule["not_title"])))
    for suffix, a, t in out:
        other = {k: v for k, v in rule.items() if k != suffix.replace("-", "_")}
        if not rule_matches(other, a, t) or rule_matches(rule, a, t):
            raise CaseError(f"no window that only `{suffix.replace('-', '_')}` takes out of rule {rule}")
    return out


def group_cases(groups):
    """One case per app-group rule, and one per `not_app` or `not_title`
    field of a rule (`/not-app`, `/not-title`). A case's step is `groups:`,
    and its expectation the sorted names of every app group the window is
    in."""
    out = []
    apps = {n: g for n, g in groups.items() if g["kind"] == "app"}

    def member(app, title):
        return sorted(n for n, other in apps.items() if any(rule_matches(r, app, title) for r in other["rules"]))

    def add(cid, app, title):
        test = {"app": app}
        if title:
            test["title"] = title
        out.append(case(cid, base_context(test), [("groups:", member(app, title))]))

    for name, g in sorted(apps.items()):
        for i, rule in enumerate(g["rules"], 1):
            app, title = window_for(rule)
            if name not in member(app, title):
                raise CaseError(f"`{name}` rule {i}: sample not in its own group")
            add(f"groups.{name}/{i}", app, title)
            for suffix, a, t in excluded_windows(rule):
                add(f"groups.{name}/{i}/{suffix}", a, t)
    return out
