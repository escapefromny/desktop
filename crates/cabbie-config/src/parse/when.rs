//! Parses `when` clauses into [`Condition`]s.

use toml::de::DeValue;

use super::pattern::{APP, DEVICE, TITLE, matcher};
use super::scope::{Lookup, Scope};
use super::value::{Val, boolean, check_keys, mismatch, one_or_many, string, table};
use crate::condition::Condition;
use crate::context::{Context, KbType};
use crate::error::Diag;
use crate::features::Feature;
use crate::settings::{Setting, SettingValue};
use crate::state::{StateKind, StateValue};
use crate::version::VersionReq;

pub(crate) const KEYS: &[&str] = &[
    "app",
    "not_app",
    "title",
    "not_title",
    "device",
    "not_device",
    "kbtype",
    "context",
    "desktop",
    "distro",
    "desktop_version",
    "feature",
    "setting",
    "numlock",
    "capslock",
    "state",
];

/// Parses a `when` value, or reports every problem in it.
pub(crate) fn condition(d: &mut Diag<'_>, v: &Val<'_>, scope: &mut Scope<'_>) -> Option<Condition> {
    let t = table(d, v)?;
    check_keys(d, t, KEYS, "when");
    let mut c = Condition::default();
    let mut ok = true;
    for (key, slot, place) in [
        ("app", &mut c.app, APP),
        ("not_app", &mut c.not_app, APP),
        ("title", &mut c.title, TITLE),
        ("not_title", &mut c.not_title, TITLE),
        ("device", &mut c.device, DEVICE),
        ("not_device", &mut c.not_device, DEVICE),
    ] {
        if let Some(v) = t.get(key) {
            *slot = matcher(d, v, scope.groups, place, key);
            ok &= slot.is_some();
        }
    }
    if let Some(v) = t.get("kbtype") {
        c.kbtype = names(d, v, "kbtype", KbType::from_name, KbType::names_list)
            .map(|l| l.into_iter().collect());
        ok &= c.kbtype.is_some();
    }
    if let Some(v) = t.get("context") {
        c.context = names(d, v, "context", Context::from_name, Context::names_list)
            .map(|l| l.into_iter().collect());
        ok &= c.context.is_some();
    }
    for (key, slot) in [("desktop", &mut c.desktop), ("distro", &mut c.distro)] {
        if let Some(v) = t.get(key) {
            *slot = environment_names(d, v, key);
            ok &= slot.is_some();
        }
    }
    if let Some(v) = t.get("desktop_version") {
        match versions(d, v) {
            Some(reqs) => c.desktop_version = reqs,
            None => ok = false,
        }
    }
    if let Some(v) = t.get("feature") {
        c.feature = string(d, v).and_then(|name| {
            let f = Feature::from_name(name);
            if f.is_none() {
                d.error(
                    v.span().start,
                    format!(
                        "unknown feature `{name}`; expected one of: {}",
                        Feature::names_list()
                    ),
                );
            }
            f
        });
        ok &= c.feature.is_some();
    }
    if let Some(v) = t.get("setting") {
        ok &= settings(d, v, &mut c.setting);
    }
    for (key, slot) in [("numlock", &mut c.numlock), ("capslock", &mut c.capslock)] {
        if let Some(v) = t.get(key) {
            *slot = boolean(d, v);
            ok &= slot.is_some();
        }
    }
    if let Some(v) = t.get("state") {
        ok &= states(d, v, scope, &mut c.state);
    }
    ok.then_some(c)
}

/// One or more names from a closed vocabulary.
fn names<T>(
    d: &mut Diag<'_>,
    v: &Val<'_>,
    what: &str,
    from_name: fn(&str) -> Option<T>,
    choices: fn() -> String,
) -> Option<Vec<T>> {
    any_of(d, v, what, |d, item| {
        let name = string(d, item)?;
        let found = from_name(name);
        if found.is_none() {
            d.error(
                item.span().start,
                format!("unknown {what} `{name}`; expected one of: {}", choices()),
            );
        }
        found
    })
}

/// Desktop or distro names: letters, digits, `.`, `_` and `-`; lower-cased.
fn environment_names(d: &mut Diag<'_>, v: &Val<'_>, what: &str) -> Option<Vec<String>> {
    any_of(d, v, what, |d, item| {
        let name = string(d, item)?;
        let valid = !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
        if !valid {
            d.error(
                item.span().start,
                format!("invalid {what} name `{name}`; use letters, digits, `.`, `_` and `-`"),
            );
        }
        valid.then(|| name.to_ascii_lowercase())
    })
}

fn versions(d: &mut Diag<'_>, v: &Val<'_>) -> Option<Vec<VersionReq>> {
    any_of(d, v, "desktop_version", |d, item| {
        let text = string(d, item)?;
        VersionReq::parse(text)
            .map_err(|reason| d.error(item.span().start, reason))
            .ok()
    })
}

/// One value, or a non-empty list of values any of which may match.
fn any_of<T>(
    d: &mut Diag<'_>,
    v: &Val<'_>,
    what: &str,
    mut one: impl FnMut(&mut Diag<'_>, &Val<'_>) -> Option<T>,
) -> Option<Vec<T>> {
    let list = one_or_many(v);
    if list.is_empty() {
        d.error(
            v.span().start,
            format!("empty list for `{what}` matches nothing"),
        );
        return None;
    }
    let mut out = Vec::new();
    let mut ok = true;
    for item in list {
        match one(d, item) {
            Some(x) => out.push(x),
            None => ok = false,
        }
    }
    ok.then_some(out)
}

/// `setting = { name = value | [values…], … }`.
fn settings(d: &mut Diag<'_>, v: &Val<'_>, out: &mut Vec<(Setting, Vec<SettingValue>)>) -> bool {
    let Some(t) = table(d, v) else { return false };
    let mut ok = true;
    for (key, value) in t.iter() {
        let Some(setting) = Setting::from_name(key.get_ref()) else {
            d.error(
                key.span().start,
                format!(
                    "unknown setting `{}`; expected one of: {}",
                    key.get_ref(),
                    Setting::names_list()
                ),
            );
            ok = false;
            continue;
        };
        match any_of(d, value, setting.name(), |d, item| {
            setting_value(d, setting, item)
        }) {
            Some(values) => out.push((setting, values)),
            None => ok = false,
        }
    }
    ok
}

/// A value for `setting`: a bool, or one of its choice names.
pub(crate) fn setting_value(
    d: &mut Diag<'_>,
    setting: Setting,
    v: &Val<'_>,
) -> Option<SettingValue> {
    let Some(choices) = setting.choices() else {
        return boolean(d, v).map(SettingValue::Bool);
    };
    let name = string(d, v)?;
    let value = setting.choice(name);
    if value.is_none() {
        d.error(
            v.span().start,
            format!(
                "`{name}` is not a value of `{setting}`; expected one of: {}",
                choices.join(", ")
            ),
        );
    }
    value
}

/// `state = { name = value | [values…], … }`.
fn states(
    d: &mut Diag<'_>,
    v: &Val<'_>,
    scope: &Scope<'_>,
    out: &mut Vec<(crate::state::StateId, Vec<StateValue>)>,
) -> bool {
    let Some(t) = table(d, v) else { return false };
    let mut ok = true;
    for (key, value) in t.iter() {
        let name = key.get_ref().as_ref();
        let (id, kind) = match scope.states.lookup(name) {
            Lookup::Found(found) => found,
            Lookup::Missing => {
                d.error(key.span().start, unknown_state(name));
                ok = false;
                continue;
            }
            Lookup::Broken => {
                ok = false;
                continue;
            }
        };
        let values = any_of(d, value, name, |d, item| match (kind, item.get_ref()) {
            (StateKind::Bool, DeValue::Boolean(b)) => Some(StateValue::Bool(*b)),
            (StateKind::Str, DeValue::String(s)) => Some(StateValue::Str(s.as_ref().into())),
            _ => {
                mismatch(d, item, &format!("{} for state `{name}`", kind.describe()));
                None
            }
        });
        match values {
            Some(values) => out.push((id, values)),
            None => ok = false,
        }
    }
    ok
}

pub(crate) fn unknown_state(name: &str) -> String {
    format!("unknown state variable `{name}`; declare it in settings.toml as [state.{name}]")
}
