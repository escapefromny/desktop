"""Comparing the reference's effect for each case with cabbie's."""

from dataclasses import dataclass, field

from . import divergences, report

MATCH, GAP, NOT_COMPARED = "match", "gap", "not compared"


@dataclass
class Outcome:
    ctx: dict
    steps: list
    taps: int
    probe: bool
    toshy: dict
    cabbie_kind: object = None
    cabbie_tokens: list = field(default_factory=list)
    cabbie_bind: bool = False
    cabbie_decisions: list = field(default_factory=list)
    status: str = NOT_COMPARED
    reason: str = ""
    categories: list = field(default_factory=list)
    multi_lang_quirk: bool = False

    # The fields divergences.classify reads.
    @property
    def kind(self):
        return self.ctx["kind"]

    @property
    def toshy_rule(self):
        return self.toshy.get("rule")

    @property
    def toshy_rule_name(self):
        return self.toshy.get("rule_name")

    @property
    def toshy_origin(self):
        return self.toshy.get("origins") or []

    @property
    def toshy_tokens(self):
        return self.toshy.get("tokens") or []

    @property
    def multi_lang(self):
        return bool(self.ctx.get("multi_lang"))

    @property
    def cabbie_diagnostic(self):
        return divergences.is_diagnostic_decision(self.cabbie_decisions, self.cabbie_tokens)


def judge(outcome, cabbie_kind, result, error):
    """Fills in cabbie's side of `outcome` and decides its status."""
    outcome.cabbie_kind = cabbie_kind
    if result is not None:
        outcome.cabbie_tokens = result.output
        outcome.cabbie_bind = report.is_bind(result)
        outcome.cabbie_decisions = result.decisions
    if outcome.toshy.get("unsupported"):
        outcome.status, outcome.reason = NOT_COMPARED, "reference: " + outcome.toshy["unsupported"]
    elif error is not None:
        outcome.status, outcome.reason = NOT_COMPARED, "cabbie: " + error
    elif outcome.toshy_tokens != outcome.cabbie_tokens or bool(outcome.toshy.get("bind")) != outcome.cabbie_bind:
        outcome.status = GAP
    else:
        outcome.status = MATCH
    return outcome


def run_context(runner, args, ctx, cases):
    """Outcomes for every case of one context, and cabbie's context kind
    (None when no run succeeded)."""
    outcomes, kind = [], None
    by_taps = {}
    for c in cases:
        if len(c["steps"]) == 1:
            by_taps.setdefault(c["taps"], []).append(c)
    for taps, group in sorted(by_taps.items()):
        steps = list(dict.fromkeys(c["steps"][0] for c in group))
        results = runner.singles(args, steps, taps)
        for c in group:
            k, res, err = results[c["steps"][0]]
            kind = kind or k
            outcomes.append(_outcome(ctx, c, k, res, err))
    for c in cases:
        if len(c["steps"]) > 1:
            k, res, err = runner.sequence(args, c["steps"], c["taps"])
            kind = kind or k
            outcomes.append(_outcome(ctx, c, k, res, err))
    return outcomes, kind


def _outcome(ctx, case, kind, result, error):
    o = Outcome(ctx, case["steps"], case["taps"], case.get("probe", False), case["toshy"],
                multi_lang_quirk=bool(case.get("multi_lang_quirk")))
    return judge(o, kind, result, error)


def classify_all(outcomes, enabled, diag_names):
    """Sets each gap's divergence categories; returns the diagnostics rules
    found."""
    diag_rules = divergences.diagnostic_rules(o for o in outcomes if o.status != NOT_COMPARED)
    for o in outcomes:
        if o.status == GAP:
            o.categories = divergences.classify(o, enabled, diag_rules, diag_names)
    return diag_rules
