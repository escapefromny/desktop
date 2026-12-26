"""toshy-parity: compares a reference Toshy config with `cabbie test`.

See tools/toshy-parity/README.md. The output names the reference's rules
and is private: never commit it.
"""

import argparse
import hashlib
import os
import re
import sys
from concurrent.futures import ThreadPoolExecutor

from . import cabbie_run, compare, divergences, render
from .loader_process import LoaderError, run_loader
from .toshy import contexts as C

SHIPPED_TREE = "/usr/share/escapefromny/keys"
KEY_HEADER = "/usr/include/linux/input-event-codes.h"


def _pair(text):
    name, sep, value = text.partition("=")
    if not sep or not name:
        raise argparse.ArgumentTypeError(f"expected name=value, got {text!r}")
    return name, value


def parser():
    p = argparse.ArgumentParser(prog="toshy-parity", description=__doc__.splitlines()[0])
    p.add_argument("--toshy", default=os.path.join("~", "toshy-reference", "toshy_config.py"),
                   help="the reference config; its directory holds the modules it imports")
    p.add_argument("--reference-root", help="where the config's imports live (default: its directory)")
    p.add_argument("--cabbie", required=True, help="the cabbie binary")
    p.add_argument("--defaults", help="the defaults tree cabbie loads (as the user tree)")
    p.add_argument("--output", "-o", help="write the report here instead of stdout (never inside a repository)")
    p.add_argument("--no-filter", action="append", default=[], metavar="CATEGORY",
                   help=f"show a divergence category instead of filtering it ({', '.join(divergences.IDS)}, all)")
    p.add_argument("--show-filtered", action="store_true", help="also list the filtered gaps")
    p.add_argument("--kbtype", action="append", default=[], help="only these keyboard types")
    p.add_argument("--app", action="append", default=[], help="only these window classes (and the generic app)")
    p.add_argument("--all-shortcuts", action="store_true",
                   help="test every shortcut in every context, not only those of the rules active there")
    p.add_argument("--no-sequences", action="store_true", help="skip two-step cases after state changes")
    p.add_argument("--no-env-variants", action="store_true", help="skip desktop, distro and version variants")
    p.add_argument("--toshy-setting", action="append", default=[], type=_pair, metavar="NAME=VALUE",
                   help="a reference preference to load with")
    p.add_argument("--setting", action="append", default=[], type=_pair, metavar="NAME=VALUE",
                   help="a cabbie setting to run with")
    p.add_argument("--feature-off", action="append", default=[], metavar="NAME",
                   help="a feature turned off on both sides")
    p.add_argument("--diagnostics-rule", action="append", default=[], metavar="REGEX",
                   help="reference rule names to treat as diagnostics rules (G10)")
    p.add_argument("--probe-key", default="J", help="the key pressed with each modifier in key probes")
    p.add_argument("--key-header", default=KEY_HEADER, help="linux/input-event-codes.h")
    p.add_argument("--jobs", type=int, default=os.cpu_count() or 2)
    return p


def _setting_value(v):
    low = v.lower()
    if low in ("true", "false"):
        return low == "true"
    return int(v) if re.fullmatch(r"-?\d+", v) else v


def inside_repository(path):
    d = os.path.dirname(os.path.abspath(path))
    while True:
        if os.path.exists(os.path.join(d, ".git")):
            return d
        parent = os.path.dirname(d)
        if parent == d:
            return None
        d = parent


def _sha256(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def main(argv=None):
    args = parser().parse_args(argv)
    try:
        enabled = divergences.parse_switches(args.no_filter)
        diag_names = [re.compile(r, re.I) for r in args.diagnostics_rule]
    except (ValueError, re.error) as e:
        print(f"toshy-parity: {e}", file=sys.stderr)
        return 2
    if args.output and inside_repository(args.output):
        print(f"toshy-parity: refusing to write {args.output}: it is inside the repository at "
              f"{inside_repository(args.output)}", file=sys.stderr)
        return 2
    config = os.path.abspath(os.path.expanduser(args.toshy))
    for path, what in ((config, "reference config"), (args.cabbie, "cabbie binary"),
                       (args.key_header, "key header")):
        if not os.path.isfile(path):
            print(f"toshy-parity: no {what} at {path}", file=sys.stderr)
            return 2
    if args.defaults and not os.path.isdir(args.defaults):
        print(f"toshy-parity: no defaults tree at {args.defaults}", file=sys.stderr)
        return 2
    request = {
        "ref_root": os.path.abspath(args.reference_root or os.path.dirname(config)),
        "config": config, "key_header": os.path.abspath(args.key_header),
        "kbtypes": args.kbtype, "apps": args.app, "all_shortcuts": args.all_shortcuts,
        "sequences": not args.no_sequences, "features_off": args.feature_off,
        "toshy_settings": {k: _setting_value(v) for k, v in args.toshy_setting},
        "probe_key": args.probe_key.upper(),
    }
    try:
        loads = [run_loader(request)]
        variants = [] if args.no_env_variants else C.env_variants(loads[0]["env_values"])[1:]
        with ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
            loads += list(pool.map(lambda v: run_loader(dict(
                request, reduced=True, env=v,
                toshy_env={g: v[f] for g, f in C.ENV_GLOBALS.items() if f in v})), variants))
    except LoaderError as e:
        print(f"toshy-parity: {e}", file=sys.stderr)
        return 1
    operator_settings = dict(args.setting)
    try:
        outcomes, context_gaps = _compare(args, loads, enabled, operator_settings)
    except cabbie_run.CabbieConfigError as e:
        print(f"toshy-parity: cabbie could not load its config tree:\n{e}", file=sys.stderr)
        return 1
    compare.classify_all(outcomes, enabled, diag_names)
    text = render.render(_meta(args, config, loads, variants), outcomes, context_gaps,
                         enabled, show_filtered=args.show_filtered)
    if args.output:
        with open(args.output, "w", encoding="utf-8") as f:
            f.write(text)
    else:
        sys.stdout.write(text)
    return 0


def _compare(args, loads, enabled, operator_settings):
    work = []
    for load in loads:
        by_ctx = {}
        for case in load["cases"]:
            by_ctx.setdefault(case["ctx"], []).append(case)
        for i, ctx in enumerate(load["contexts"]):
            work.append((ctx, by_ctx.get(i, [])))
    outcomes, context_gaps = [], []
    with cabbie_run.defaults_home(args.defaults) as home:
        runner = cabbie_run.Runner(os.path.abspath(args.cabbie), home)

        def one(item):
            ctx, cases = item
            cargs = cabbie_run.context_args(ctx, enabled, operator_settings, args.feature_off)
            return ctx, compare.run_context(runner, cargs, ctx, cases)

        with ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
            for ctx, (found, kind) in pool.map(one, work):
                outcomes.extend(found)
                if kind is not None and kind != ctx["kind"]:
                    context_gaps.append((ctx, ctx["kind"], kind))
    return outcomes, context_gaps


def _meta(args, config, loads, variants):
    base = loads[0]
    rules = base["rules"]
    blocked = sorted({b for load in loads for b in load.get("blocked", [])})
    errors = sum(sum(load["condition_errors"].values()) for load in loads)
    forced = sum(1 for load in loads for c in load["contexts"] if c.get("forced"))
    meta = {
        "reference config": f"{config} (sha256 {_sha256(config)})",
        "cabbie": os.path.abspath(args.cabbie),
        "defaults tree": os.path.abspath(args.defaults) if args.defaults else "the installed trees",
        "reference rules": f"{rules['keymap']} keymaps, {rules['modmap']} modmaps, "
                           f"{rules['multipurpose']} multipurpose modmaps ({rules['generated']} generated)",
        "contexts": f"{sum(len(load['contexts']) for load in loads)} "
                    f"({len(variants)} environment variants); keyboard types: {', '.join(base['kbtypes'])}",
        "keymap entries no Mac shortcut reaches where active": base["unreachable"],
        "loader: blocked attempts": f"{len(blocked)}" + (f" ({'; '.join(blocked[:5])})" if blocked else ""),
        "loader: condition errors": errors,
        "loader: contexts whose keyboard type had to be forced": forced,
    }
    if os.path.isdir(SHIPPED_TREE):
        meta["warning"] = f"{SHIPPED_TREE} exists; cabbie loads it under the defaults tree"
    return meta
