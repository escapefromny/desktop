//! Shared helpers for the config integration tests.
#![allow(dead_code)]

use cabbie_config::{
    Condition, Config, Context, Facts, Features, Focus, KbType, Settings, Source, Sources,
    StateValue,
};

/// Builds sources from `(path, text)` pairs. `settings.toml` and
/// `groups.toml` go in their slots; `keymaps/…` and `modmaps/…` files are
/// kept in the given order.
pub fn sources(files: &[(&str, &str)]) -> Sources {
    let mut s = Sources::default();
    for &(path, text) in files {
        let source = Source::new(path, text);
        match path {
            "settings.toml" => s.settings = Some(source),
            "groups.toml" => s.groups = Some(source),
            p if p.starts_with("keymaps/") => s.keymaps.push(source),
            p if p.starts_with("modmaps/") => s.modmaps.push(source),
            p => panic!("unexpected test path {p}"),
        }
    }
    s
}

pub fn load(files: &[(&str, &str)]) -> Config {
    Config::from_sources(&sources(files)).unwrap_or_else(|e| panic!("load failed:\n{e}"))
}

/// Every error, as `path:line:col: reason`.
pub fn errors(files: &[(&str, &str)]) -> Vec<String> {
    match Config::from_sources(&sources(files)) {
        Ok(_) => panic!("expected errors, but the config loaded"),
        Err(e) => e.iter().map(ToString::to_string).collect(),
    }
}

/// The single error, which must be at `path:line:col` with this reason.
pub fn assert_error(files: &[(&str, &str)], expected: &str) {
    let found = errors(files);
    assert_eq!(found, [expected], "errors for {files:?}");
}

/// A settings.toml holding one timeout override with `when`, followed by
/// `states` (state declarations), so a `when` clause can be tested on its
/// own. The clause starts at line 3, column 8.
pub fn when_settings(states: &str, when: &str) -> String {
    format!("[[timeouts.override]]\nsuspend_ms = 1\nwhen = {when}\n{states}")
}

/// Loads a `when` clause through [`when_settings`] and returns the config;
/// the condition is `cfg.timeouts().overrides()[0].when()`.
pub fn when_config(groups: &str, states: &str, when: &str) -> Config {
    let settings = when_settings(states, when);
    load(&[("groups.toml", groups), ("settings.toml", &settings)])
}

pub fn condition(cfg: &Config) -> &Condition {
    cfg.timeouts().overrides()[0].when()
}

/// Owned facts with neutral defaults, for building [`Facts`].
pub struct World {
    pub focus: Focus,
    pub device: String,
    pub kbtype: KbType,
    pub context: Context,
    pub desktop: String,
    pub distro: String,
    pub desktop_version: Option<u32>,
    pub features: Features,
    pub settings: Settings,
    pub numlock: bool,
    pub capslock: bool,
    pub state: Vec<StateValue>,
}

impl World {
    pub fn new() -> World {
        World {
            focus: Focus::default(),
            device: "kbd".into(),
            kbtype: KbType::Apple,
            context: Context::Gui,
            desktop: "GNOME".into(),
            distro: "ubuntu".into(),
            desktop_version: Some(49),
            features: Features::defaults(),
            settings: Settings::default(),
            numlock: false,
            capslock: false,
            state: Vec::new(),
        }
    }

    pub fn app(mut self, wm_class: &str) -> World {
        self.focus.wm_class = wm_class.into();
        self
    }

    pub fn title(mut self, title: &str) -> World {
        self.focus.title = title.into();
        self
    }

    pub fn facts(&self) -> Facts<'_> {
        Facts {
            focus: &self.focus,
            device: &self.device,
            kbtype: self.kbtype,
            context: self.context,
            desktop: &self.desktop,
            distro: &self.distro,
            desktop_version: self.desktop_version,
            features: self.features,
            settings: &self.settings,
            numlock: self.numlock,
            capslock: self.capslock,
            state: &self.state,
        }
    }

    pub fn matches(&self, c: &Condition) -> bool {
        c.matches(&self.facts())
    }
}
