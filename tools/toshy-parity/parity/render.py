"""The gap report: plain text, one finding per block, grouped so that a
difference shared by many contexts is listed once."""

from collections import Counter, OrderedDict

from . import divergences
from .compare import GAP, MATCH, NOT_COMPARED


def context_label(ctx):
    parts = [f"app={ctx['app']}"]
    if ctx.get("title"):
        parts.append(f"title={ctx['title']!r}")
    parts.append(f"kbtype={ctx['kbtype']}")
    for k in ("desktop", "distro", "desktop_version"):
        if ctx.get(k):
            parts.append(f"{k}={ctx[k]}")
    if ctx.get("numlock"):
        parts.append("numlock=on")
    if ctx.get("multi_lang"):
        parts.append("multi_lang=on")
    return " ".join(parts)


def tokens_text(tokens):
    return ", ".join(tokens) if tokens else "none"


def step_text(o):
    text = " then ".join(o.steps)
    return text + (f" (taps {o.taps})" if o.taps != 1 else "")


def _decision_text(o):
    for d in o.cabbie_decisions:
        if d.kind in ("keymap", "multitap"):
            return f'{d.origin} "{d.name}"'
    return "role defaults" if any(d.kind == "defaults" for d in o.cabbie_decisions) else "-"


def group_gaps(gaps):
    """(kind, step, reference result, cabbie result, rule, decision) -> outcomes, in first-seen order."""
    groups = OrderedDict()
    for o in gaps:
        key = (o.kind, step_text(o), tokens_text(o.toshy_tokens) + (" [bind]" if o.toshy.get("bind") else ""),
               tokens_text(o.cabbie_tokens) + (" [bind]" if o.cabbie_bind else ""),
               o.toshy_rule_name or "passthrough", _decision_text(o))
        groups.setdefault(key, []).append(o)
    return groups


def render(meta, outcomes, context_gaps, enabled, show_filtered=False, max_contexts=12):
    out = []
    w = out.append
    status = Counter(o.status for o in outcomes)
    gaps = [o for o in outcomes if o.status == GAP and not o.categories]
    filtered = [o for o in outcomes if o.status == GAP and o.categories]
    w("toshy-parity gap report (private: never commit this output)")
    for k, v in meta.items():
        w(f"{k}: {v}")
    w("divergence filters: " + ", ".join(
        f"{c.id} {'on' if c.id in enabled else 'off'}" for c in divergences.CATEGORIES))
    w(f"cases: {len(outcomes)}; matches: {status[MATCH]}; gaps: {len(gaps)}; "
      f"filtered: {len(filtered)}; not compared: {status[NOT_COMPARED]}")
    per_cat = Counter(c for o in filtered for c in o.categories)
    if per_cat:
        w("filtered by category: " + ", ".join(f"{k} {v}" for k, v in sorted(per_cat.items())))
    w(f"context gaps: {len(context_gaps)}")
    w("")
    if context_gaps:
        groups = Counter((ctx["app"], ctx.get("title") or "", t, c) for ctx, t, c in context_gaps)
        w(f"== Context gaps (the reference and cabbie disagree on the context kind): "
          f"{len(groups)} apps, {len(context_gaps)} contexts ==")
        for (app, title, t, c), n in groups.items():
            where = f"app={app}" + (f" title={title!r}" if title else "")
            w(f"{where}: reference {t}, cabbie {c} ({n} contexts)")
        w("")
    _gap_section(w, "Shortcut gaps", gaps, max_contexts)
    if show_filtered and filtered:
        _gap_section(w, "Filtered gaps (intentional divergences)", filtered, max_contexts,
                     with_categories=True)
    not_compared = Counter(o.reason for o in outcomes if o.status == NOT_COMPARED)
    if not_compared:
        w("== Not compared ==")
        for reason, n in not_compared.most_common():
            w(f"{n:6d}  {reason}")
        w("")
    return "\n".join(out).rstrip() + "\n"


def _gap_section(w, title, gaps, max_contexts, with_categories=False):
    groups = group_gaps(gaps)
    w(f"== {title}: {len(groups)} distinct, {len(gaps)} cases ==")
    for (kind, step, toshy, cabbie, rule, decision), members in groups.items():
        w(f"{kind} {step}")
        w(f"  reference: {toshy}   ({rule})")
        w(f"  cabbie:    {cabbie}   ({decision})")
        if with_categories:
            cats = sorted({c for o in members for c in o.categories})
            w(f"  divergence: {', '.join(cats)}")
        labels = list(dict.fromkeys(context_label(o.ctx) for o in members))
        shown = labels[:max_contexts]
        more = len(labels) - len(shown)
        w(f"  contexts ({len(labels)}): " + "; ".join(shown) + (f"; and {more} more" if more else ""))
    w("")
