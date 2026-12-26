//! The validated, compiled config the engine consumes, and the in-memory
//! sources it is built from.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::action::Action;
use crate::chord::InputCombo;

use crate::devices::DeviceRules;
use crate::error::{Diag, Errors};
use crate::features::Features;
use crate::keymap::{Keymap, Modmap};
use crate::options::{Launcher, Notifications, ScreenFocus};
use crate::parse::scope::{GroupTable, Scope};
use crate::parse::{groups, keymap, modmap, settings};
use crate::pattern::{Group, Groups};
use crate::settings::Settings;
use crate::state::States;
use crate::timeouts::{Throttle, Timeouts};

/// One config file's path and contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub path: PathBuf,
    pub text: String,
}

impl Source {
    pub fn new(path: impl Into<PathBuf>, text: impl Into<String>) -> Self {
        Source {
            path: path.into(),
            text: text.into(),
        }
    }
}

/// The files of one merged config tree, ready to validate. Modmap and keymap
/// files are in evaluation (filename) order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sources {
    pub settings: Option<Source>,
    pub groups: Option<Source>,
    pub modmaps: Vec<Source>,
    pub keymaps: Vec<Source>,
}

/// A validated, compiled config. It is immutable: runtime changes to
/// features, settings and state live in the engine, starting from the
/// defaults here.
#[derive(Debug)]
pub struct Config {
    pub(crate) groups: Groups,
    pub(crate) states: States,
    pub(crate) features: Features,
    pub(crate) settings: Settings,
    pub(crate) timeouts: Timeouts,
    pub(crate) throttle: Throttle,
    pub(crate) launcher: Launcher,
    pub(crate) screen_focus: ScreenFocus,
    pub(crate) devices: DeviceRules,
    pub(crate) notifications: Notifications,
    pub(crate) modmaps: Vec<Modmap>,
    pub(crate) keymaps: Vec<Keymap>,
}

impl Default for Config {
    /// The config of an empty tree: no keymaps and every default.
    fn default() -> Self {
        Config::from_sources(&Sources::default()).expect("an empty tree is valid")
    }
}

impl Config {
    /// Validates and compiles `sources`. Either every file is valid and the
    /// whole config is returned, or every error found is: nothing partial
    /// escapes, so a caller keeps its previous config on `Err`.
    ///
    /// Errors come in file order (`groups.toml`, `settings.toml`, modmap
    /// files, keymap files) and by position within each file.
    pub fn from_sources(sources: &Sources) -> Result<Config, Errors> {
        let mut errors = Vec::new();
        let mut groups = match &sources.groups {
            Some(src) => {
                let mut d = Diag::new(&src.path, &src.text);
                let table = groups::parse(&mut d);
                errors.extend(d.finish());
                table
            }
            None => GroupTable::default(),
        };
        let (file, states) = match &sources.settings {
            Some(src) => {
                let mut d = Diag::new(&src.path, &src.text);
                let parsed = settings::parse(&mut d, &mut groups);
                errors.extend(d.finish());
                parsed
            }
            None => Default::default(),
        };
        let mut scope = Scope {
            groups: &mut groups,
            states: &states,
        };
        let mut modmaps = Vec::new();
        for src in &sources.modmaps {
            let path: Arc<Path> = src.path.as_path().into();
            let mut d = Diag::new(&src.path, &src.text);
            modmaps.extend(modmap::modmaps(&mut d, &path, &mut scope));
            errors.extend(d.finish());
        }
        let mut keymaps = Vec::new();
        for src in &sources.keymaps {
            let path: Arc<Path> = src.path.as_path().into();
            let mut d = Diag::new(&src.path, &src.text);
            keymaps.extend(keymap::keymaps(&mut d, &path, &mut scope));
            errors.extend(d.finish());
        }
        if let Some(e) = Errors::new(errors) {
            return Err(e);
        }
        Ok(Config {
            groups: groups.groups,
            states: file.states,
            features: file.features,
            settings: file.settings,
            timeouts: file.timeouts,
            throttle: file.throttle,
            launcher: file.launcher,
            screen_focus: file.screen_focus,
            devices: file.devices,
            notifications: file.notifications,
            modmaps,
            keymaps,
        })
    }

    /// Every modmap and multipurpose modmap, in evaluation order: modmap
    /// files by filename, tables by position in their file.
    pub fn modmaps(&self) -> &[Modmap] {
        &self.modmaps
    }

    /// Every keymap, in evaluation order: keymap files by filename, tables
    /// by position in their file.
    pub fn keymaps(&self) -> &[Keymap] {
        &self.keymaps
    }

    /// The first keymap, in evaluation order, that has an entry for `combo`
    /// and for which `active` holds, with that entry's action. `active` is
    /// asked only about keymaps that have an entry for `combo`, in order,
    /// and not again once one answers true.
    pub fn lookup(
        &self,
        combo: &InputCombo,
        mut active: impl FnMut(&Keymap) -> bool,
    ) -> Option<(&Keymap, &Action)> {
        self.keymaps
            .iter()
            .filter_map(|k| k.get(combo).map(|a| (k, a)))
            .find(|(k, _)| active(k))
    }

    /// The group named `name` (without `@`), such as `terminals`.
    pub fn group(&self, name: &str) -> Option<&Group> {
        self.groups.get(name).map(|g| &**g)
    }

    /// Every group.
    pub fn groups(&self) -> &Groups {
        &self.groups
    }

    /// The declared state variables.
    pub fn states(&self) -> &States {
        &self.states
    }

    /// The configured feature flags (runtime toggles start from these).
    pub fn features(&self) -> Features {
        self.features
    }

    /// The configured settings (runtime toggles start from these).
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn timeouts(&self) -> &Timeouts {
        &self.timeouts
    }

    pub fn throttle(&self) -> Throttle {
        self.throttle
    }

    pub fn launcher(&self) -> &Launcher {
        &self.launcher
    }

    pub fn screen_focus(&self) -> ScreenFocus {
        self.screen_focus
    }

    pub fn devices(&self) -> &DeviceRules {
        &self.devices
    }

    pub fn notifications(&self) -> Notifications {
        self.notifications
    }
}
