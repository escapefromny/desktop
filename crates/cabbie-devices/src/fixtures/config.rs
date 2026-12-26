//! Config fixtures: a config, its device rules or its settings from one
//! `settings.toml`.

use cabbie_config::{Config, DeviceRules, Settings, Source, Sources};

/// A config with this `settings.toml`, which must be valid.
pub fn config(settings_toml: &str) -> Config {
    let sources = Sources {
        settings: Some(Source::new("settings.toml", settings_toml)),
        ..Sources::default()
    };
    Config::from_sources(&sources).expect("fixture settings.toml is valid")
}

/// The device rules in this `settings.toml`.
pub fn rules(settings_toml: &str) -> DeviceRules {
    config(settings_toml).devices().clone()
}

/// The settings in this `settings.toml`.
pub fn settings(settings_toml: &str) -> Settings {
    *config(settings_toml).settings()
}
