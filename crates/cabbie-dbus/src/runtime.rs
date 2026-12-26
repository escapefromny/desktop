//! Runtime toggles (keys.md, Features and settings): the feature flags and
//! settings changed through `SetFeature` and `SetSetting`, kept in
//! `runtime.toml` and layered over the config's values. They are never
//! written into the config tree.
//!
//! The file holds only what was set at runtime, so a value the user never
//! toggled keeps following the config, including across reloads:
//!
//! ```toml
//! [features]
//! dialog_ergo = false
//!
//! [settings]
//! capslock_mode = "esc_and_cmd"
//! forced_numpad = false
//! ```

mod store;
#[cfg(test)]
mod tests;

pub use store::{RUNTIME_FILE, RuntimeStore, StoreError, runtime_path};

use std::collections::BTreeMap;
use std::fmt::Write as _;

use cabbie_config::settings::SettingError;
use cabbie_config::{Feature, Features, Setting, SettingValue, Settings};
use toml::de::{DeTable, DeValue};

const FEATURES: &str = "features";
const SETTINGS: &str = "settings";

/// The feature and setting values set at runtime.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuntimeState {
    features: BTreeMap<Feature, bool>,
    settings: BTreeMap<Setting, SettingValue>,
}

impl RuntimeState {
    /// The runtime value of `feature`, if one was set.
    pub fn feature(&self, feature: Feature) -> Option<bool> {
        self.features.get(&feature).copied()
    }

    /// The runtime value of `setting`, if one was set.
    pub fn setting(&self, setting: Setting) -> Option<SettingValue> {
        self.settings.get(&setting).copied()
    }

    /// Whether nothing was set at runtime.
    pub fn is_empty(&self) -> bool {
        self.features.is_empty() && self.settings.is_empty()
    }

    /// Records `feature` as `on`. Returns whether the stored value changed.
    pub fn set_feature(&mut self, feature: Feature, on: bool) -> bool {
        self.features.insert(feature, on) != Some(on)
    }

    /// Records `setting` as `value`, refusing a value `setting` cannot take.
    /// Returns whether the stored value changed. On error nothing changes.
    pub fn set_setting(
        &mut self,
        setting: Setting,
        value: SettingValue,
    ) -> Result<bool, SettingError> {
        Settings::default().set(setting, value)?;
        Ok(self.settings.insert(setting, value) != Some(value))
    }

    /// The config's `features` and `settings` with the runtime values on
    /// top.
    pub fn apply(&self, features: Features, settings: &Settings) -> (Features, Settings) {
        let mut features = features;
        for (&f, &on) in &self.features {
            features.set(f, on);
        }
        let mut settings = *settings;
        for (&s, &v) in &self.settings {
            // Every stored value was validated by `set_setting` or `parse`.
            settings.set(s, v).expect("stored runtime setting is valid");
        }
        (features, settings)
    }

    /// Parses `runtime.toml`. Whatever cannot be used (a syntax error, an
    /// unknown name, a value of the wrong type or not allowed) is left out
    /// and described in the returned list, one entry per problem; the rest
    /// is kept, in file order. A syntax error leaves the whole file out.
    pub fn parse(text: &str) -> (RuntimeState, Vec<String>) {
        let mut state = RuntimeState::default();
        let doc = match DeTable::parse(text) {
            Ok(doc) => doc,
            Err(e) => {
                let problem = format!("invalid TOML: {}", e.message().trim_end());
                return (state, vec![problem]);
            }
        };
        // (byte offset, problem), sorted into file order at the end.
        let mut problems = Vec::new();
        for (key, value) in doc.get_ref() {
            let section = key.get_ref().as_ref();
            let DeValue::Table(table) = value.get_ref() else {
                let problem = format!("`{section}`: expected a table");
                problems.push((key.span().start, problem));
                continue;
            };
            for (name, value) in table {
                let at = name.span().start;
                let name = name.get_ref().as_ref();
                let outcome = match section {
                    FEATURES => state.parse_feature(name, value.get_ref()),
                    SETTINGS => state.parse_setting(name, value.get_ref()),
                    _ => Err("unknown section".to_owned()),
                };
                if let Err(why) = outcome {
                    problems.push((at, format!("`{section}.{name}`: {why}")));
                }
            }
        }
        problems.sort_by_key(|&(at, _)| at);
        (state, problems.into_iter().map(|(_, p)| p).collect())
    }

    fn parse_feature(&mut self, name: &str, value: &DeValue<'_>) -> Result<(), String> {
        let feature = Feature::from_name(name).ok_or("unknown feature")?;
        let DeValue::Boolean(on) = *value else {
            return Err("expected true or false".into());
        };
        self.set_feature(feature, on);
        Ok(())
    }

    fn parse_setting(&mut self, name: &str, value: &DeValue<'_>) -> Result<(), String> {
        let setting = Setting::from_name(name).ok_or("unknown setting")?;
        let value = match (setting.choices(), value) {
            (None, DeValue::Boolean(b)) => SettingValue::Bool(*b),
            (Some(_), DeValue::String(s)) => setting
                .choice(s)
                .ok_or_else(|| format!("`{s}` is not a value of `{setting}`"))?,
            (None, _) => return Err("expected true or false".into()),
            (Some(_), _) => return Err("expected a string".into()),
        };
        self.set_setting(setting, value)
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// The `runtime.toml` text for this state. [`RuntimeState::parse`]
    /// reads it back unchanged.
    pub fn to_toml(&self) -> String {
        let mut out = String::from(
            "# Runtime toggles, written by cabbie. Values here override settings.toml\n\
             # in the config tree, which they never change. cabbie reads this file\n\
             # when it starts: to go back to the config's value, stop cabbie and\n\
             # delete the line (or this file).\n",
        );
        if !self.features.is_empty() {
            out.push_str("\n[features]\n");
            for (f, on) in &self.features {
                let _ = writeln!(out, "{f} = {on}");
            }
        }
        if !self.settings.is_empty() {
            out.push_str("\n[settings]\n");
            for (s, v) in &self.settings {
                // Choice names are fixed identifiers: nothing needs escaping.
                let _ = match v {
                    SettingValue::Bool(b) => writeln!(out, "{s} = {b}"),
                    SettingValue::Choice(c) => writeln!(out, "{s} = \"{c}\""),
                };
            }
        }
        out
    }
}
