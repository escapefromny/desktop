"""Intentional divergences (keys-defaults.md, Intentional divergences; the
inventory README's D1-D6; Brandon's G10 and G11), filtered by category.

Some categories change how a context is run (`run_flags`); the others
recognize a gap after the comparison (`classify`). Every category can be
switched off, so that its gaps show up in the report.
"""

from dataclasses import dataclass

from . import notation


@dataclass(frozen=True)
class Category:
    id: str
    summary: str
    how: str


CATEGORIES = (
    Category("D1", "PC keyboards map by label",
             "contexts on a Windows-type keyboard run with pc_layout = position"),
    Category("D2", "virtual devices are not grabbed",
             "nothing to filter: the tool models one test keyboard, never device grabbing"),
    Category("D3", "the deprecated double-tap helper and commented-out rules",
             "gaps whose reference action comes from the deprecated helper"),
    Category("D4", "option_chars defaults to us",
             "cabbie runs with option_chars = off, the reference default, unless set"),
    Category("D5", "Enter-to-rename also resets on app change",
             "nothing to filter: no case switches apps between steps"),
    Category("D6", "diagnostics texts are cabbie's own wording",
             "gaps where cabbie's decision is a diagnostics one"),
    Category("G10", "diagnostics are GUI and terminal only",
             "gaps in remote contexts on a reference rule that is a diagnostics one"),
    Category("G11", "multi_lang follows keys.md as written",
             "gaps with multi_lang on where the reference changes its own result"),
)
IDS = tuple(c.id for c in CATEGORIES)

# The reference's deprecated double-tap helper, as keys-defaults.md names it.
DEPRECATED_HELPER = "isDoubleTap"

# The shipped slot that holds the diagnostics rules (inventory README,
# Ordering).
DIAGNOSTICS_SLOT = "keymaps/99-diagnostics.toml"


def parse_switches(off):
    """The set of enabled category ids, given the ids switched off
    (`all` switches every one off). Raises ValueError on an unknown id."""
    off = {o.strip().upper() for o in off if o.strip()}
    if "ALL" in off:
        return set()
    unknown = off - set(IDS)
    if unknown:
        raise ValueError(f"unknown divergence category: {', '.join(sorted(unknown))}"
                         f" (known: {', '.join(IDS)}, all)")
    return set(IDS) - off


def cabbie_kbtype(toshy_kbtype, enabled):
    """cabbie's --kbtype (and extra settings) for a reference keyboard type.
    The reference's Windows type is a PC keyboard mapped by position; with
    D1 on cabbie runs it that way, with D1 off under cabbie's default."""
    if toshy_kbtype == "windows":
        if "D1" in enabled:
            return "pc", {"pc_layout": "position"}
        return "pc", {}
    return toshy_kbtype, {}


def run_settings(enabled, operator_settings):
    """Settings D4 adds to every cabbie run, unless the operator set them."""
    extra = {}
    if "D4" in enabled and "option_chars" not in operator_settings:
        extra["option_chars"] = "off"
    return extra


def is_diagnostic_decision(decisions, output):
    """Whether cabbie answered a step with a diagnostics rule: one from the
    diagnostics slot, or one whose output is an effect rather than keys."""
    for d in decisions:
        path = d.origin.rsplit(":", 2)[0]
        if path.endswith(DIAGNOSTICS_SLOT):
            return True
    return any(t.startswith(("builtin(", "notify(")) for t in output)


def diagnostic_rules(gaps_and_matches):
    """Reference rule indices that cabbie answers with diagnostics in some
    GUI or terminal context."""
    rules = set()
    for c in gaps_and_matches:
        if c.kind != notation.REMOTE and c.toshy_rule is not None and c.cabbie_diagnostic:
            rules.add(c.toshy_rule)
    return rules


def classify(gap, enabled, diag_rules, diag_names):
    """The enabled categories a gap belongs to.

    `gap` carries: kind (the reference's context kind), toshy_rule (index or
    None), toshy_rule_name, toshy_origin (qualified names of the callables
    behind the reference action), cabbie_diagnostic, toshy_tokens,
    multi_lang (bool) and multi_lang_quirk (the reference's result for the
    step changes with multi_lang)."""
    found = []
    if "D3" in enabled and any(DEPRECATED_HELPER in q for q in gap.toshy_origin):
        found.append("D3")
    rule_is_diag = gap.toshy_rule in diag_rules or (
        gap.toshy_rule_name is not None and any(p.search(gap.toshy_rule_name) for p in diag_names))
    if "D6" in enabled and gap.kind != notation.REMOTE and gap.cabbie_diagnostic:
        found.append("D6")
    if "G10" in enabled and gap.kind == notation.REMOTE and rule_is_diag:
        found.append("G10")
    if "G11" in enabled and gap.multi_lang and gap.multi_lang_quirk:
        found.append("G11")
    return found
