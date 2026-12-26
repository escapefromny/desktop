//! The structured sections of `settings.toml`: launcher, timeouts,
//! throttle, devices and notifications.

use std::time::Duration;

use toml::de::DeValue;

use super::scope::Scope;
use super::value::{
    Val, argv, array, boolean, check_keys, chord_at, int_in, mismatch, string, table,
};
use super::when::condition;
use crate::context::KbType;
use crate::devices::{DeviceMatch, DeviceOverride, DeviceRules, is_synthetic_id};
use crate::error::Diag;
use crate::features::Features;
use crate::options::{Launcher, Notifications, ScreenFocus};
use crate::settings::Settings;
use crate::state::States;
use crate::timeouts::{TIMEOUTS, Throttle, TimeoutOverride, TimeoutValues, Timeouts};

/// Everything `settings.toml` defines.
#[derive(Debug)]
pub(crate) struct SettingsFile {
    pub(crate) features: Features,
    pub(crate) settings: Settings,
    pub(crate) states: States,
    pub(crate) timeouts: Timeouts,
    pub(crate) throttle: Throttle,
    pub(crate) launcher: Launcher,
    pub(crate) screen_focus: ScreenFocus,
    pub(crate) devices: DeviceRules,
    pub(crate) notifications: Notifications,
}

impl Default for SettingsFile {
    fn default() -> Self {
        SettingsFile {
            features: Features::defaults(),
            settings: Settings::default(),
            states: States::default(),
            timeouts: Timeouts::default(),
            throttle: Throttle::default(),
            launcher: Launcher::default(),
            screen_focus: ScreenFocus::default(),
            devices: DeviceRules::default(),
            notifications: Notifications::default(),
        }
    }
}

/// `launcher = "Shift-Ctrl-Space"` or `launcher = { exec = ["prog", "arg"] }`.
pub(crate) fn launcher(d: &mut Diag<'_>, v: &Val<'_>) -> Option<Launcher> {
    match v.get_ref() {
        DeValue::String(s) => chord_at(d, v.span(), s).map(Launcher::Chord),
        DeValue::Table(t) => {
            check_keys(d, t, &["exec"], "launcher");
            match t.get("exec") {
                Some(e) => argv(d, e).map(Launcher::Exec),
                None => {
                    d.error(v.span().start, "a launcher table needs `exec`");
                    None
                }
            }
        }
        _ => {
            mismatch(d, v, "a chord string or an `exec` table");
            None
        }
    }
}

/// The timeout keys in one table, in [`TIMEOUTS`] order.
fn timeout_values(d: &mut Diag<'_>, t: &super::value::Table<'_>) -> [Option<Duration>; 5] {
    TIMEOUTS.map(|(_, key, lo, hi)| {
        let v = t.get(key)?;
        let ms = int_in(d, v, lo as i64, hi as i64, &format!("`{key}`"))?;
        Some(Duration::from_millis(ms as u64))
    })
}

/// `[timeouts]` with optional `[[timeouts.override]]` tables.
pub(crate) fn timeouts(d: &mut Diag<'_>, v: &Val<'_>, scope: &mut Scope<'_>) -> Timeouts {
    let mut out = Timeouts::default();
    let Some(t) = table(d, v) else { return out };
    let mut keys: Vec<&str> = TIMEOUTS.iter().map(|&(_, key, _, _)| key).collect();
    keys.push("override");
    check_keys(d, t, &keys, "[timeouts]");
    let mut global = TimeoutValues::default();
    for (slot, value) in global.slots().into_iter().zip(timeout_values(d, t)) {
        if let Some(value) = value {
            *slot = value;
        }
    }
    out.global = global;
    let Some(list) = t.get("override").and_then(|o| array(d, o)) else {
        return out;
    };
    keys.pop();
    keys.push("when");
    for item in list {
        let Some(o) = table(d, item) else { continue };
        check_keys(d, o, &keys, "a timeout override");
        let values = timeout_values(d, o);
        let named = TIMEOUTS.iter().any(|&(_, key, _, _)| o.contains_key(key));
        if !named {
            d.error(
                item.span().start,
                "a timeout override needs at least one timeout",
            );
        }
        let when = match o.get("when") {
            Some(w) => condition(d, w, scope),
            None => {
                d.error(item.span().start, "a timeout override needs `when`");
                None
            }
        };
        if let Some(when) = when {
            out.overrides.push(TimeoutOverride { when, values });
        }
    }
    out
}

/// `[throttle]`: `pre_ms` and `post_ms`, each 0–150.
pub(crate) fn throttle(d: &mut Diag<'_>, v: &Val<'_>) -> Throttle {
    let mut out = Throttle::default();
    let Some(t) = table(d, v) else { return out };
    check_keys(d, t, &["pre_ms", "post_ms"], "[throttle]");
    let max = Throttle::MAX_MS as i64;
    for (key, slot) in [("pre_ms", &mut out.pre), ("post_ms", &mut out.post)] {
        if let Some(ms) = t
            .get(key)
            .and_then(|v| int_in(d, v, 0, max, &format!("`{key}`")))
        {
            *slot = Duration::from_millis(ms as u64);
        }
    }
    out
}

const MATCH_KEYS: [&str; 4] = ["name", "path", "id", "uniq"];

/// `[devices]`: `include`, `exclude` and `keypad_exclude` lists of device
/// matches, and `[[devices.override]]` tables of a match plus `kbtype`.
pub(crate) fn devices(d: &mut Diag<'_>, v: &Val<'_>) -> DeviceRules {
    let mut out = DeviceRules::default();
    let Some(t) = table(d, v) else { return out };
    check_keys(
        d,
        t,
        &["include", "exclude", "keypad_exclude", "override"],
        "[devices]",
    );
    for (key, list) in [
        ("include", &mut out.include),
        ("exclude", &mut out.exclude),
        ("keypad_exclude", &mut out.keypad_exclude),
    ] {
        let Some(items) = t.get(key).and_then(|v| array(d, v)) else {
            continue;
        };
        list.extend(items.iter().filter_map(|item| device_match(d, item, false)));
    }
    let Some(items) = t.get("override").and_then(|v| array(d, v)) else {
        return out;
    };
    for item in items {
        let Some(device) = device_match(d, item, true) else {
            continue;
        };
        let kbtype = table(d, item).and_then(|o| match o.get("kbtype") {
            None => {
                d.error(item.span().start, "a device override needs `kbtype`");
                None
            }
            Some(k) => string(d, k).and_then(|name| {
                let kb = KbType::from_name(name);
                if kb.is_none() {
                    d.error(
                        k.span().start,
                        format!(
                            "unknown kbtype `{name}`; expected one of: {}",
                            KbType::names_list()
                        ),
                    );
                }
                kb
            }),
        });
        if let Some(kbtype) = kbtype {
            out.overrides.push(DeviceOverride { device, kbtype });
        }
    }
    out
}

/// A device name string, or a table with exactly one of `name`, `path`,
/// `id` or `uniq` (plus `kbtype` in an override).
fn device_match(d: &mut Diag<'_>, v: &Val<'_>, is_override: bool) -> Option<DeviceMatch> {
    let (key, value) = match v.get_ref() {
        DeValue::String(_) if !is_override => ("name", v),
        DeValue::Table(t) => {
            let mut allowed = MATCH_KEYS.to_vec();
            if is_override {
                allowed.push("kbtype");
            }
            check_keys(d, t, &allowed, "a device rule");
            let present: Vec<_> = MATCH_KEYS
                .iter()
                .filter_map(|&k| t.get(k).map(|v| (k, v)))
                .collect();
            let [(key, value)] = present[..] else {
                d.error(
                    v.span().start,
                    "a device rule needs exactly one of name, path, id, uniq",
                );
                return None;
            };
            (key, value)
        }
        _ => {
            mismatch(
                d,
                v,
                if is_override {
                    "a table"
                } else {
                    "a device name or a table"
                },
            );
            return None;
        }
    };
    let text = string(d, value)?;
    let at = value.span().start;
    let problem = match key {
        _ if text.is_empty() => Some(format!("empty device {key}")),
        "path" if !text.starts_with("/dev/input/") => {
            Some("device paths start with /dev/input/".to_owned())
        }
        "id" if !is_synthetic_id(text) => Some(format!(
            "invalid device id `{text}`; expected b<bus>:v<vendor>:p<product>:e<version>:n<hash>[@<phys>]"
        )),
        _ => None,
    };
    if let Some(reason) = problem {
        d.error(at, reason);
        return None;
    }
    let text = text.to_owned();
    Some(match key {
        "name" => DeviceMatch::Name(text),
        "path" => DeviceMatch::Path(text),
        "id" => DeviceMatch::Id(text),
        _ => DeviceMatch::Uniq(text),
    })
}

/// `[notifications]`: `capslock`, `numlock`, `forced_numpad`, `config_errors`.
pub(crate) fn notifications(d: &mut Diag<'_>, v: &Val<'_>) -> Notifications {
    let mut out = Notifications::default();
    let Some(t) = table(d, v) else { return out };
    check_keys(
        d,
        t,
        &["capslock", "numlock", "forced_numpad", "config_errors"],
        "[notifications]",
    );
    for (key, slot) in [
        ("capslock", &mut out.capslock),
        ("numlock", &mut out.numlock),
        ("forced_numpad", &mut out.forced_numpad),
        ("config_errors", &mut out.config_errors),
    ] {
        if let Some(b) = t.get(key).and_then(|v| boolean(d, v)) {
            *slot = b;
        }
    }
    out
}
