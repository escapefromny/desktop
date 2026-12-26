//! `settings.toml`: features, settings, state declarations, timeouts,
//! throttle, launcher, screen focus, devices and notifications. Every
//! section is optional; anything left out keeps its default.

use toml::de::DeValue;

use super::scope::{GroupTable, Scope, StateTable, is_identifier};
use super::settings_more as more;
use super::value::{Table, Val, boolean, check_keys, check_top_keys, mismatch, string, table};
use super::when::setting_value;
use crate::error::Diag;
use crate::features::{Feature, Features};
use crate::settings::{Setting, Settings};
use crate::state::{Reset, StateDecl, StateId, StateKind, StateValue, States};

pub(crate) use more::SettingsFile;

const TOP: &[&str] = &[
    "launcher",
    "features",
    "settings",
    "state",
    "timeouts",
    "throttle",
    "screen_focus",
    "devices",
    "notifications",
];

/// Parses `settings.toml`. State declarations come first so that `when`
/// clauses in the same file can refer to them. On a syntax error the state
/// table is poisoned, so other files' references are not reported.
pub(crate) fn parse(d: &mut Diag<'_>, groups: &mut GroupTable) -> (SettingsFile, StateTable) {
    let text = d.text;
    let Some(doc) = super::config_document(d, text) else {
        let states = StateTable {
            poisoned: true,
            ..StateTable::default()
        };
        return (SettingsFile::default(), states);
    };
    let doc = doc.get_ref();
    check_top_keys(d, doc, TOP, "settings.toml");
    let mut file = SettingsFile::default();
    let mut states = StateTable::default();
    if let Some(v) = doc.get("state") {
        file.states = state_decls(d, v, &mut states);
    }
    let mut scope = Scope {
        groups,
        states: &states,
    };
    if let Some(v) = doc.get("features") {
        file.features = features(d, v);
    }
    if let Some(v) = doc.get("settings") {
        file.settings = settings(d, v);
    }
    if let Some(l) = doc.get("launcher").and_then(|v| more::launcher(d, v)) {
        file.launcher = l;
    }
    if let Some(v) = doc.get("timeouts") {
        file.timeouts = more::timeouts(d, v, &mut scope);
    }
    if let Some(v) = doc.get("throttle") {
        file.throttle = more::throttle(d, v);
    }
    if let Some(t) = doc.get("screen_focus").and_then(|v| table(d, v)) {
        check_keys(d, t, &["watch"], "[screen_focus]");
        if let Some(watch) = t.get("watch").and_then(|v| boolean(d, v)) {
            file.screen_focus.watch = watch;
        }
    }
    if let Some(v) = doc.get("devices") {
        file.devices = more::devices(d, v);
    }
    if let Some(v) = doc.get("notifications") {
        file.notifications = more::notifications(d, v);
    }
    (file, states)
}

fn features(d: &mut Diag<'_>, v: &Val<'_>) -> Features {
    let mut features = Features::defaults();
    let Some(t) = table(d, v) else {
        return features;
    };
    for (key, value) in t.iter() {
        match Feature::from_name(key.get_ref()) {
            Some(f) => {
                if let Some(on) = boolean(d, value) {
                    features.set(f, on);
                }
            }
            None => d.error(
                key.span().start,
                format!(
                    "unknown feature `{}`; expected one of: {}",
                    key.get_ref(),
                    Feature::names_list()
                ),
            ),
        }
    }
    features
}

fn settings(d: &mut Diag<'_>, v: &Val<'_>) -> Settings {
    let mut settings = Settings::default();
    let Some(t) = table(d, v) else {
        return settings;
    };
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
            continue;
        };
        if let Some(sv) = setting_value(d, setting, value) {
            settings
                .set(setting, sv)
                .expect("setting_value only returns valid values");
        }
    }
    settings
}

/// `[state.NAME]` tables: `default` (a bool or string, which sets the
/// variable's kind), an optional `type` (`"bool"` or `"string"`, which must
/// agree with the default) and an optional `reset`.
fn state_decls(d: &mut Diag<'_>, v: &Val<'_>, out: &mut StateTable) -> States {
    let mut decls = Vec::new();
    let Some(t) = table(d, v) else {
        out.poisoned = true;
        return States::default();
    };
    for (key, value) in t.iter() {
        let name = key.get_ref().as_ref();
        let decl = if is_identifier(name) {
            state_decl(d, name, value)
        } else {
            d.error(
                key.span().start,
                format!("invalid state variable name `{name}`; use letters, digits and `_`"),
            );
            None
        };
        match decl {
            Some(decl) => {
                let id = StateId(u16::try_from(decls.len()).expect("fewer than 65536 variables"));
                out.found.insert(name.to_owned(), (id, decl.kind()));
                decls.push(decl);
            }
            None => {
                out.broken.insert(name.to_owned());
            }
        }
    }
    States(decls)
}

fn state_decl(d: &mut Diag<'_>, name: &str, v: &Val<'_>) -> Option<StateDecl> {
    let t: &Table<'_> = table(d, v)?;
    check_keys(
        d,
        t,
        &["type", "default", "reset"],
        &format!("[state.{name}]"),
    );
    let kind = match t.get("type") {
        None => Some(None),
        Some(tv) => string(d, tv).and_then(|s| match s {
            "bool" => Some(Some(StateKind::Bool)),
            "string" => Some(Some(StateKind::Str)),
            _ => {
                d.error(
                    tv.span().start,
                    format!("unknown state type `{s}`; expected bool, string"),
                );
                None
            }
        }),
    };
    let default = match t.get("default") {
        None => {
            d.error(v.span().start, format!("[state.{name}] needs a `default`"));
            None
        }
        Some(dv) => {
            let value = match dv.get_ref() {
                DeValue::Boolean(b) => Some(StateValue::Bool(*b)),
                DeValue::String(s) => Some(StateValue::Str(s.as_ref().into())),
                _ => None,
            };
            match (value, kind.flatten()) {
                (Some(value), Some(k)) if value.kind() != k => {
                    mismatch(
                        d,
                        dv,
                        &format!("{} for a `{}` variable", k.describe(), type_name(k)),
                    );
                    None
                }
                (Some(value), _) => Some(value),
                (None, Some(k)) => {
                    mismatch(
                        d,
                        dv,
                        &format!("{} for a `{}` variable", k.describe(), type_name(k)),
                    );
                    None
                }
                (None, None) => {
                    mismatch(d, dv, "a boolean or a string");
                    None
                }
            }
        }
    };
    let reset = match t.get("reset") {
        None => Some(None),
        Some(rv) => string(d, rv).and_then(|s| match Reset::from_name(s) {
            Some(r) => Some(Some(r)),
            None => {
                d.error(
                    rv.span().start,
                    format!(
                        "unknown reset `{s}`; expected one of: {}",
                        Reset::names_list()
                    ),
                );
                None
            }
        }),
    };
    kind?;
    Some(StateDecl {
        name: name.to_owned(),
        default: default?,
        reset: reset?,
    })
}

fn type_name(kind: StateKind) -> &'static str {
    match kind {
        StateKind::Bool => "bool",
        StateKind::Str => "string",
    }
}
