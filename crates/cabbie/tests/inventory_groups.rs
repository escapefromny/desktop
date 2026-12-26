//! The shipped groups against groups.md (keys-defaults.md, Groups;
//! tools/inventory-tests/README.md, Groups).
//!
//! `tests/inventory/groups.rules` holds every group's rules from the
//! inventory: an app group's with each `app` split on its top-level `|`,
//! a title group's as one `title` rule per top-level alternative. The
//! compiled shipped groups are flattened the same way, with `@group`
//! references expanded, and each group must hold exactly the same rules.
//! The group cases only check that each inventory rule's sample lands in
//! the right groups, and title groups only through the keymaps that use
//! them, so this is what catches a rule added to a group that no sample
//! hits.

#[path = "inventory/alternatives.rs"]
mod alternatives;
#[path = "inventory/cases.rs"]
#[allow(dead_code)]
mod cases;
mod support;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use alternatives::split_top;
use cabbie_config::{Config, GroupKind, Matcher};
use support::{config, defaults_dir};

/// A rule's app, not_app, title and not_title, each as written or empty.
type Rule = [String; 4];

const FIELDS: [&str; 4] = ["app", "not_app", "title", "not_title"];

/// A title or `not_` field as written: its patterns joined by `|`, then
/// any group it refers to as `@name` (which no inventory field holds).
fn field(m: Option<&Matcher>) -> String {
    let Some(m) = m else { return String::new() };
    let mut parts: Vec<String> = m.patterns().map(|p| p.source().to_owned()).collect();
    parts.extend(m.groups().map(|g| format!("@{}", g.name())));
    parts.join("|")
}

/// Every rule `m` stands for in app position, `@group`s expanded.
fn flatten(m: &Matcher, out: &mut Vec<Rule>) {
    for p in m.patterns() {
        for alt in split_top(p.source()) {
            out.push([alt, String::new(), String::new(), String::new()]);
        }
    }
    for g in m.groups() {
        flatten(g.matcher(), out);
    }
    for r in m.rules() {
        let rest = [field(r.not_app()), field(r.title()), field(r.not_title())];
        let Some(app) = r.app() else {
            let [a, b, c] = rest;
            out.push([String::new(), a, b, c]);
            continue;
        };
        let mut apps = Vec::new();
        flatten(app, &mut apps);
        for [alt, x, y, z] in apps {
            assert!(
                x.is_empty() && y.is_empty() && z.is_empty(),
                "a rule's app refers to a group with rules of its own ({alt})"
            );
            let [a, b, c] = rest.clone();
            out.push([alt, a, b, c]);
        }
    }
}

/// Every rule `m` stands for in title position, `@group`s expanded: one
/// title-only rule per top-level alternative.
fn flatten_titles(m: &Matcher, out: &mut Vec<Rule>) {
    assert!(
        m.rules().next().is_none(),
        "a title matcher holds app rules"
    );
    for p in m.patterns() {
        for alt in split_top(p.source()) {
            out.push([String::new(), String::new(), alt, String::new()]);
        }
    }
    for g in m.groups() {
        flatten_titles(g.matcher(), out);
    }
}

/// Every group of `cfg`, app and title, with its rules sorted.
fn shipped(cfg: &Config) -> BTreeMap<String, Vec<Rule>> {
    cfg.groups()
        .iter()
        .map(|g| {
            let mut rules = Vec::new();
            match g.kind() {
                GroupKind::App => flatten(g.matcher(), &mut rules),
                GroupKind::Title => flatten_titles(g.matcher(), &mut rules),
            }
            rules.sort();
            (g.name().to_owned(), rules)
        })
        .collect()
}

/// `groups.rules`, parsed.
fn expected() -> BTreeMap<String, Vec<Rule>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/inventory/groups.rules");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut groups: BTreeMap<String, Vec<Rule>> = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        if line.starts_with('#') {
            continue;
        }
        let at = format!("groups.rules:{}", n + 1);
        let mut parts = line.split('\t');
        let name = parts.next().filter(|s| !s.is_empty());
        let name = name.unwrap_or_else(|| panic!("{at}: no group name"));
        let mut rule = Rule::default();
        let mut last = None;
        for part in parts {
            let (k, v) = part
                .split_once('=')
                .unwrap_or_else(|| panic!("{at}: expected field=pattern, found `{part}`"));
            let i = FIELDS.iter().position(|f| *f == k);
            let i = i.unwrap_or_else(|| panic!("{at}: unknown field `{k}`"));
            assert!(last < Some(i), "{at}: `{k}` repeated or out of order");
            assert!(!v.is_empty(), "{at}: empty `{k}`");
            rule[i] = cases::unescape(v);
            last = Some(i);
        }
        assert!(last.is_some(), "{at}: a rule with no fields");
        groups.entry(name.to_owned()).or_default().push(rule);
    }
    for rules in groups.values_mut() {
        rules.sort();
    }
    groups
}

/// What differs between `want` and `got`, one line per group, rule or
/// count; empty when they are equal.
fn differences(
    want: &BTreeMap<String, Vec<Rule>>,
    got: &BTreeMap<String, Vec<Rule>>,
) -> Vec<String> {
    let mut out = Vec::new();
    let names: std::collections::BTreeSet<_> = want.keys().chain(got.keys()).collect();
    for name in names {
        let (Some(w), Some(g)) = (want.get(name), got.get(name)) else {
            let side = if want.contains_key(name) {
                "missing from"
            } else {
                "extra in"
            };
            out.push(format!("group `{name}` {side} the shipped tree"));
            continue;
        };
        let before = out.len();
        for r in w.iter().filter(|r| !g.contains(r)) {
            out.push(format!("`{name}` lacks {r:?}"));
        }
        for r in g.iter().filter(|r| !w.contains(r)) {
            out.push(format!("`{name}` has the extra rule {r:?}"));
        }
        if out.len() == before && w != g {
            out.push(format!("`{name}` repeats a rule: {g:?}"));
        }
    }
    out
}

#[test]
fn the_shipped_groups_hold_the_inventory_rules() {
    let want = expected();
    let got = shipped(&config());
    let diff = differences(&want, &got);
    assert!(
        diff.is_empty(),
        "groups.toml against groups.md:\n{}",
        diff.join("\n")
    );
    // A check that compares nothing would pass too.
    assert!(
        want.len() > 10 && want.values().all(|r| !r.is_empty()),
        "{want:?}"
    );
}

#[test]
fn the_merged_remmina_rule_is_the_inventory_two() {
    // groups.toml writes Remmina's two app ids as one alternation, and
    // groups.md as two rules; split, they are the same.
    let rules = &shipped(&config())["remotes"];
    let not_title = "remmina remote desktop client";
    for app in ["org.remmina.remmina", "remmina"] {
        let rule = [app.into(), String::new(), String::new(), not_title.into()];
        assert!(rules.contains(&rule), "{app}: {rules:?}");
    }
}

#[test]
fn the_title_group_is_compared() {
    // keys-defaults.md, Groups: "`thunderbird_compose_titles`: `Write:.*`
    // and `Compose:.*`" (lowercase, as every pattern is case-insensitive).
    let both: Vec<Rule> = ["compose:.*", "write:.*"]
        .map(|t| [String::new(), String::new(), t.into(), String::new()])
        .into();
    assert_eq!(expected()["thunderbird_compose_titles"], both);
    assert_eq!(shipped(&config())["thunderbird_compose_titles"], both);
}

#[test]
fn a_rule_added_to_a_shipped_group_is_caught() {
    // The check above would pass on a comparison that accepts anything.
    let text = fs::read_to_string(defaults_dir().join("groups.toml")).unwrap();
    // Each mutant: the group's opening, the pattern added to it, and the
    // field of the extra rule that pattern becomes.
    let mutants = [
        ("terminals = [", "foot", 0),
        ("remotes = [", "foot", 0),
        ("sigint_preventer = [", "foot", 0),
        ("thunderbird_compose_titles = [", "re:.*", 2),
    ];
    for (n, (anchor, added, at)) in mutants.into_iter().enumerate() {
        assert_eq!(text.matches(anchor).count(), 1, "{anchor}");
        let dir = std::env::temp_dir().join(format!("cabbie-groups-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("groups.toml"),
            text.replace(anchor, &format!("{anchor}\"{added}\", ")),
        )
        .unwrap();
        let loaded = cabbie_config::load(&[defaults_dir(), dir.clone()]);
        let _ = fs::remove_dir_all(&dir);
        let diff = differences(&expected(), &shipped(&loaded.unwrap()));
        let group = anchor.trim_end_matches(" = [");
        let mut rule = Rule::default();
        rule[at] = added.into();
        let extra = format!("`{group}` has the extra rule {rule:?}");
        assert_eq!(diff, [extra], "{anchor}");
    }
}

#[test]
fn a_lost_rule_a_changed_field_and_a_lost_group_are_caught() {
    let want = expected();
    let mut got = want.clone();
    got.get_mut("terminals").unwrap().pop();
    got.get_mut("jetbrains").unwrap()[0][1] = "jetbrains-.*".into();
    got.remove("sublimes");
    got.insert("extra".into(), Vec::new());
    let diff = differences(&want, &got);
    assert_eq!(
        diff.iter()
            .filter(|d| d.starts_with("`terminals` lacks"))
            .count(),
        1
    );
    assert!(
        diff.iter().any(|d| d.starts_with("`jetbrains` lacks")),
        "{diff:?}"
    );
    assert!(
        diff.iter()
            .any(|d| d.starts_with("`jetbrains` has the extra rule")),
        "{diff:?}"
    );
    assert!(diff.contains(&"group `sublimes` missing from the shipped tree".into()));
    assert!(diff.contains(&"group `extra` extra in the shipped tree".into()));
}

#[test]
fn a_repeated_rule_is_caught() {
    let want = expected();
    let mut got = want.clone();
    let terminals = got.get_mut("terminals").unwrap();
    terminals.push(terminals[0].clone());
    terminals.sort();
    assert_eq!(differences(&want, &got).len(), 1);
}
