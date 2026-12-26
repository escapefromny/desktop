//! Parses pattern values: a pattern string, a `@group`, an app rule table,
//! or a list of those.

use toml::de::DeValue;

use super::scope::{GroupLookup, Lookup};
use super::value::{Val, check_keys, mismatch, one_or_many};
use crate::error::Diag;
use crate::pattern::{GroupKind, Item, Matcher, Pattern, Rule};

/// What a pattern value is tested against.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// wm_class and app_id: app patterns, app groups and (where `rules` is
    /// set) app rule tables.
    App,
    /// The window title: title patterns and title groups.
    Title,
    /// The device name: patterns only.
    Device,
}

/// Where a pattern value appears.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) target: Target,
    /// App rule tables are allowed (not inside another rule).
    pub(crate) rules: bool,
    /// An empty list is allowed: only in group definitions.
    pub(crate) empty: bool,
}

pub(crate) const APP: Place = Place {
    target: Target::App,
    rules: true,
    empty: false,
};
pub(crate) const TITLE: Place = Place {
    target: Target::Title,
    rules: false,
    empty: false,
};
pub(crate) const DEVICE: Place = Place {
    target: Target::Device,
    rules: false,
    empty: false,
};
const RULE_APP: Place = Place {
    rules: false,
    ..APP
};

/// The place for the definition of a group of `kind`.
pub(crate) fn group_place(kind: GroupKind) -> Place {
    match kind {
        GroupKind::App => Place { empty: true, ..APP },
        GroupKind::Title => Place {
            empty: true,
            ..TITLE
        },
    }
}

const RULE_KEYS: &[&str] = &["app", "not_app", "title", "not_title"];

/// Parses a pattern value named `what`, or reports why it is invalid.
pub(crate) fn matcher(
    d: &mut Diag<'_>,
    v: &Val<'_>,
    groups: &mut dyn GroupLookup,
    place: Place,
    what: &str,
) -> Option<Matcher> {
    let list = one_or_many(v);
    if list.is_empty() && !place.empty {
        d.error(
            v.span().start,
            format!("empty list for `{what}` matches nothing"),
        );
        return None;
    }
    let mut items = Vec::new();
    let mut ok = true;
    for item in list {
        match item_of(d, item, groups, place) {
            Some(i) => items.push(i),
            None => ok = false,
        }
    }
    ok.then(|| Matcher::new(items))
}

fn item_of(
    d: &mut Diag<'_>,
    v: &Val<'_>,
    groups: &mut dyn GroupLookup,
    place: Place,
) -> Option<Item> {
    let at = v.span().start;
    match v.get_ref() {
        DeValue::String(s) => match s.strip_prefix('@') {
            Some(name) => group_item(d, name, at, groups, place),
            None => match Pattern::new(s) {
                Ok(p) => Some(Item::Pattern(p)),
                Err(reason) => {
                    d.error(at, reason);
                    None
                }
            },
        },
        DeValue::Table(t) if place.rules => rule(d, v, t, groups),
        DeValue::Table(_) => {
            let reason = if place.target == Target::App {
                "an app rule cannot hold another app rule"
            } else {
                "app rule tables only work in `app`, `not_app` and app groups"
            };
            d.error(at, reason);
            None
        }
        _ if place.rules => {
            mismatch(d, v, "a pattern string, `@group` or app rule table");
            None
        }
        _ if place.target == Target::Device => {
            mismatch(d, v, "a pattern string");
            None
        }
        _ => {
            mismatch(d, v, "a pattern string or `@group`");
            None
        }
    }
}

/// `{ app = …, not_app = …, title = …, not_title = … }`: every part given
/// must hold.
fn rule(
    d: &mut Diag<'_>,
    v: &Val<'_>,
    t: &super::value::Table<'_>,
    groups: &mut dyn GroupLookup,
) -> Option<Item> {
    check_keys(d, t, RULE_KEYS, "app rule");
    if !RULE_KEYS.iter().any(|k| t.contains_key(*k)) {
        d.error(
            v.span().start,
            "an app rule needs at least one of app, not_app, title, not_title",
        );
        return None;
    }
    let mut rule = Rule::default();
    let mut ok = true;
    for (key, slot, place) in [
        ("app", &mut rule.app, RULE_APP),
        ("not_app", &mut rule.not_app, RULE_APP),
        ("title", &mut rule.title, TITLE),
        ("not_title", &mut rule.not_title, TITLE),
    ] {
        if let Some(part) = t.get(key) {
            *slot = matcher(d, part, groups, place, key);
            ok &= slot.is_some();
        }
    }
    ok.then_some(Item::Rule(rule))
}

fn group_item(
    d: &mut Diag<'_>,
    name: &str,
    at: usize,
    groups: &mut dyn GroupLookup,
    place: Place,
) -> Option<Item> {
    if place.target == Target::Device {
        d.error(at, "`device` takes patterns, not groups");
        return None;
    }
    match groups.lookup(d, name, at) {
        Lookup::Found(g) => {
            let wanted = match place.target {
                Target::App => GroupKind::App,
                _ => GroupKind::Title,
            };
            if g.kind() == wanted {
                return Some(Item::Group(g));
            }
            let reason = match g.kind() {
                GroupKind::App => format!("`@{name}` is an app group; use it with app or not_app"),
                GroupKind::Title => {
                    format!("`@{name}` is a title group; use it with title or not_title")
                }
            };
            d.error(at, reason);
            None
        }
        Lookup::Missing => {
            d.error(at, format!("unknown group `@{name}`"));
            None
        }
        Lookup::Broken => None,
    }
}
