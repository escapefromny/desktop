//! Compiled `when` clauses (keys.md, Keymaps and modmaps).
//!
//! A condition is the AND of its parts; an absent part matches everything.
//! The engine can evaluate it whole with [`Condition::matches`], or read the
//! parts to split focus-dependent tests (evaluated once per focus change)
//! from per-key ones (LEDs, state).

use crate::context::{Context, Contexts, KbType, KbTypes};
use crate::features::{Feature, Features};
use crate::pattern::{Focus, Matcher};
use crate::settings::{Setting, SettingValue, Settings};
use crate::state::{StateId, StateValue};
use crate::version::VersionReq;

/// Everything a condition can test, supplied by the engine.
#[derive(Clone, Copy, Debug)]
pub struct Facts<'a> {
    pub focus: &'a Focus,
    /// Name of the device the key came from.
    pub device: &'a str,
    pub kbtype: KbType,
    pub context: Context,
    /// The normalized desktop name, such as `gnome` or `kde`.
    pub desktop: &'a str,
    /// The normalized distro ID, such as `ubuntu` or `fedora`.
    pub distro: &'a str,
    /// The desktop's major version, when known.
    pub desktop_version: Option<u32>,
    pub features: Features,
    pub settings: &'a Settings,
    pub numlock: bool,
    pub capslock: bool,
    /// Runtime state values, indexed by [`StateId::index`].
    pub state: &'a [StateValue],
}

/// A compiled `when` clause.
#[derive(Debug, Default)]
pub struct Condition {
    pub(crate) app: Option<Matcher>,
    pub(crate) not_app: Option<Matcher>,
    pub(crate) title: Option<Matcher>,
    pub(crate) not_title: Option<Matcher>,
    pub(crate) device: Option<Matcher>,
    pub(crate) not_device: Option<Matcher>,
    pub(crate) kbtype: Option<KbTypes>,
    pub(crate) context: Option<Contexts>,
    pub(crate) desktop: Option<Vec<String>>,
    pub(crate) distro: Option<Vec<String>>,
    pub(crate) desktop_version: Vec<VersionReq>,
    pub(crate) feature: Option<Feature>,
    pub(crate) setting: Vec<(Setting, Vec<SettingValue>)>,
    pub(crate) numlock: Option<bool>,
    pub(crate) capslock: Option<bool>,
    pub(crate) state: Vec<(StateId, Vec<StateValue>)>,
}

impl Condition {
    /// Whether this names the apps it applies to (`app`, a group included).
    /// A keymap without one applies to every app.
    pub fn names_app(&self) -> bool {
        self.app.is_some()
    }

    /// Whether this names the desktops or distros it applies to
    /// (`desktop`, `distro` or `desktop_version`). A keymap without one
    /// applies on every desktop.
    pub fn names_environment(&self) -> bool {
        self.desktop.is_some() || self.distro.is_some() || !self.desktop_version.is_empty()
    }

    /// Whether every part holds for `facts`.
    pub fn matches(&self, facts: &Facts<'_>) -> bool {
        self.matches_focus(facts.focus)
            && self.matches_device(facts.device)
            && self.kbtype.is_none_or(|s| s.contains(facts.kbtype))
            && self.context.is_none_or(|s| s.contains(facts.context))
            && self.matches_environment(facts.desktop, facts.distro, facts.desktop_version)
            && self.feature.is_none_or(|f| facts.features.contains(f))
            && self
                .setting
                .iter()
                .all(|(s, allowed)| allowed.contains(&facts.settings.get(*s)))
            && self.numlock.is_none_or(|on| on == facts.numlock)
            && self.capslock.is_none_or(|on| on == facts.capslock)
            && self.matches_state(facts.state)
    }

    /// The `app`, `not_app`, `title` and `not_title` parts.
    pub fn matches_focus(&self, focus: &Focus) -> bool {
        self.app.as_ref().is_none_or(|m| m.matches_app(focus))
            && self.not_app.as_ref().is_none_or(|m| !m.matches_app(focus))
            && self
                .title
                .as_ref()
                .is_none_or(|m| m.matches_text(&focus.title))
            && self
                .not_title
                .as_ref()
                .is_none_or(|m| !m.matches_text(&focus.title))
    }

    /// The `device` and `not_device` parts.
    pub fn matches_device(&self, device: &str) -> bool {
        self.device.as_ref().is_none_or(|m| m.matches_text(device))
            && self
                .not_device
                .as_ref()
                .is_none_or(|m| !m.matches_text(device))
    }

    /// The `desktop`, `distro` and `desktop_version` parts. Names compare
    /// ignoring ASCII case; any listed name or version requirement may hold.
    pub fn matches_environment(&self, desktop: &str, distro: &str, version: Option<u32>) -> bool {
        let desktop_ok = self
            .desktop
            .as_ref()
            .is_none_or(|names| names.iter().any(|n| n.eq_ignore_ascii_case(desktop)));
        let distro_ok = self
            .distro
            .as_ref()
            .is_none_or(|names| names.iter().any(|n| n.eq_ignore_ascii_case(distro)));
        let version_ok = self.desktop_version.is_empty()
            || version.is_some_and(|v| self.desktop_version.iter().any(|r| r.matches(v)));
        desktop_ok && distro_ok && version_ok
    }

    /// The `state` part: each variable must have one of its listed values.
    pub fn matches_state(&self, state: &[StateValue]) -> bool {
        self.state.iter().all(|(id, allowed)| {
            state
                .get(id.index())
                .is_some_and(|value| allowed.contains(value))
        })
    }

    /// Whether the condition has no parts and so always matches.
    pub fn is_always(&self) -> bool {
        self.app.is_none()
            && self.not_app.is_none()
            && self.title.is_none()
            && self.not_title.is_none()
            && self.device.is_none()
            && self.not_device.is_none()
            && self.kbtype.is_none()
            && self.context.is_none()
            && self.desktop.is_none()
            && self.distro.is_none()
            && self.desktop_version.is_empty()
            && self.feature.is_none()
            && self.setting.is_empty()
            && self.numlock.is_none()
            && self.capslock.is_none()
            && self.state.is_empty()
    }

    pub fn app(&self) -> Option<&Matcher> {
        self.app.as_ref()
    }
    pub fn not_app(&self) -> Option<&Matcher> {
        self.not_app.as_ref()
    }
    pub fn title(&self) -> Option<&Matcher> {
        self.title.as_ref()
    }
    pub fn not_title(&self) -> Option<&Matcher> {
        self.not_title.as_ref()
    }
    pub fn device(&self) -> Option<&Matcher> {
        self.device.as_ref()
    }
    pub fn not_device(&self) -> Option<&Matcher> {
        self.not_device.as_ref()
    }
    pub fn kbtype(&self) -> Option<KbTypes> {
        self.kbtype
    }
    pub fn context(&self) -> Option<Contexts> {
        self.context
    }
    /// Desktop names, lower-cased.
    pub fn desktop(&self) -> Option<&[String]> {
        self.desktop.as_deref()
    }
    /// Distro IDs, lower-cased.
    pub fn distro(&self) -> Option<&[String]> {
        self.distro.as_deref()
    }
    /// Requirements any of which may hold; empty when absent.
    pub fn desktop_version(&self) -> &[VersionReq] {
        &self.desktop_version
    }
    pub fn feature(&self) -> Option<Feature> {
        self.feature
    }
    /// Settings and their allowed values (any of).
    pub fn setting(&self) -> &[(Setting, Vec<SettingValue>)] {
        &self.setting
    }
    pub fn numlock(&self) -> Option<bool> {
        self.numlock
    }
    pub fn capslock(&self) -> Option<bool> {
        self.capslock
    }
    /// State variables and their allowed values (any of).
    pub fn state(&self) -> &[(StateId, Vec<StateValue>)] {
        &self.state
    }
}
