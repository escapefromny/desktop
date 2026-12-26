"""Every group's rules from groups.md, written so the Rust side can
compare them with the compiled shipped groups.toml
(crates/cabbie/tests/inventory_groups.rs).

A rule is its four fields (app, not_app, title, not_title), each the
pattern as written or empty. In an app group, a rule's `app` is split on
its top-level `|` into one rule per alternative, each keeping the other
three fields, so `a|b` and two rules `a` and `b` give the same set; the
title and `not_` fields are kept whole. A title group's rules are title
patterns only, and each is split the same way into `title` rules. The Rust
side splits the shipped patterns the same way and expands `@group`
references, so the shipped tree may write a group as alternations,
separate rules or other groups and still compare equal, while any added,
lost or changed rule does not.
"""

from cases import CaseError

FIELDS = ("app", "not_app", "title", "not_title")


def split_top(pattern):
    """`pattern`'s top-level `|` alternatives: not inside `(…)` or `[…]`,
    and not escaped."""
    out = []
    start = 0
    depth = 0
    in_class = False
    i = 0
    while i < len(pattern):
        c = pattern[i]
        if c == "\\":
            i += 2
            continue
        if in_class:
            if c == "]":
                in_class = False
        elif c == "[":
            in_class = True
            # A `]` first in the class is literal.
            if pattern[i + 1 : i + 2] == "^":
                i += 1
            if pattern[i + 1 : i + 2] == "]":
                i += 1
        elif c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
            if depth < 0:
                raise CaseError(f"unbalanced `)` in pattern `{pattern}`")
        elif c == "|" and depth == 0:
            out.append(pattern[start:i])
            start = i + 1
        i += 1
    if depth or in_class:
        raise CaseError(f"unbalanced pattern `{pattern}`")
    out.append(pattern[start:])
    return out


def rules_of(rule, kind="app"):
    """The (app, not_app, title, not_title) tuples one groups.md rule of a
    `kind` group stands for."""
    if kind == "title":
        return title_rules_of(rule)
    if kind != "app":
        raise CaseError(f"unknown group kind `{kind}`")
    if isinstance(rule, str):
        rule = {"app": rule}
    unknown = set(rule) - set(FIELDS)
    if unknown:
        raise CaseError(f"rule {rule} has unknown fields {sorted(unknown)}")
    rest = tuple(rule.get(k, "") for k in FIELDS[1:])
    if "app" not in rule:
        return [("",) + rest]
    return [(alt,) + rest for alt in split_top(rule["app"])]


def title_rules_of(rule):
    """The ("", "", title, "") tuples one title group rule stands for: its
    pattern split on its top-level `|`. A title group's patterns are tested
    against the title alone, so any other field is an error."""
    if isinstance(rule, dict):
        if set(rule) != {"title"}:
            raise CaseError(f"title group rule {rule} must have only a `title`")
        rule = rule["title"]
    return [("", "", alt, "") for alt in split_top(rule)]


def group_rules(groups):
    """{group: sorted rule tuples}, app and title groups alike, sorted by
    group name."""
    return {
        name: sorted(r for rule in g["rules"] for r in rules_of(rule, g["kind"]))
        for name, g in sorted(groups.items())
    }


def lines(groups, escape):
    """The `groups.rules` lines, one per rule: the group's name, then
    `<field>=<pattern>` for each field the rule has, separated by tabs, with
    every pattern written by `escape` (which writes a tab as `\\u{9}`)."""
    out = []
    for name, rules in group_rules(groups).items():
        for r in rules:
            fields = [f"{k}={escape(v)}" for k, v in zip(FIELDS, r) if v]
            out.append("\t".join([name] + fields))
    return out
