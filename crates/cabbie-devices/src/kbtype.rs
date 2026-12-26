//! Keyboard-type resolution (keys.md, Devices).
//!
//! The order, first hit wins:
//!
//! 1. `kbtype_override` in settings, when it names a type;
//! 2. a per-device `devices.override` entry;
//! 3. the shipped name patterns, tried by type in the order IBM,
//!    Chromebook, Windows, Apple;
//! 4. a type word in the name: `ibm`, `chromebook`, `windows` or `apple`,
//!    in that order;
//! 5. otherwise a PC keyboard, which `pc_layout` turns into `apple`
//!    (`label`, the default) or `windows` (`position`).
//!
//! A Windows name pattern or the word `windows` identifies a PC keyboard,
//! so it resolves through step 5's `pc_layout` like any other PC keyboard
//! rather than forcing `windows`: under `label`, `AT Translated Set 2
//! keyboard` is `apple` (keys.md: laptop keyboards resolve to `apple` with
//! no per-device config).
//!
//! Steps 2 to 4 are this module's ([`detect`]); steps 1 and 5 are the
//! engine's ([`cabbie_core::roles::resolve_kbtype`]), which [`resolve`]
//! applies on top so the whole order is tested in one place.

use std::fmt;

use cabbie_config::{DeviceMatch, DeviceRules, KbType, Settings};
use cabbie_core::roles::resolve_kbtype;

use crate::facts::DeviceFacts;
use crate::rules::{ShowRule, matches};

/// A name pattern: words that must all appear in the lower-cased name, in
/// this order, with anything (or nothing) between them.
type Pattern = &'static [&'static str];

/// Name patterns per type, in the order they are tried. `None` is a PC
/// keyboard. These are the name facts in the behavior inventory
/// (keys-inventory/settings.md, Keyboard type).
const PATTERNS: &[(Option<KbType>, &[Pattern])] = &[
    (
        Some(KbType::Ibm),
        &[
            &["ibm", "enhanced", "101/102-key", "keyboard"],
            &["ibm", "model", "f"],
            &["ibm", "model", "m"],
            &["ibm", "rapid", "access", "keyboard"],
            &["ibm", "space", "saver", "ii"],
        ],
    ),
    (Some(KbType::Chromebook), &[&["google", "keyboard"]]),
    (None, &[&["at", "translated", "set", "2", "keyboard"]]),
    (
        Some(KbType::Apple),
        &[
            &[
                "griffin",
                "technology,",
                "inc",
                "imate,",
                "usb",
                "to",
                "adb",
                "adaptor",
            ],
            &["hp", "touchpad", "wireless", "keyboard"],
            &["magic", "keyboard"],
            &[
                "mitsumi", "electric", "apple", "extended", "usb", "keyboard",
            ],
            &["mx", "keys", "mac", "keyboard"],
            &["usb", "to", "adb", "adapt"],
        ],
    ),
];

/// Type words, in the order they are tried. `None` is a PC keyboard.
const TYPE_WORDS: &[(&str, Option<KbType>)] = &[
    ("ibm", Some(KbType::Ibm)),
    ("chromebook", Some(KbType::Chromebook)),
    ("windows", None),
    ("apple", Some(KbType::Apple)),
];

fn pattern_matches(pattern: Pattern, lower_name: &str) -> bool {
    let mut rest = lower_name;
    pattern.iter().all(|word| match rest.find(word) {
        Some(at) => {
            rest = &rest[at + word.len()..];
            true
        }
        None => false,
    })
}

/// Which step decided a device's type.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    /// `kbtype_override` in settings.
    Forced,
    /// A `devices.override` entry.
    Override(DeviceMatch),
    /// A shipped name pattern, shown as its words.
    NamePattern(&'static [&'static str]),
    /// A type word in the name.
    TypeWord(&'static str),
    /// A PC keyboard, through `pc_layout`.
    PcLayout,
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Step::Forced => write!(f, "kbtype_override"),
            Step::Override(rule) => write!(f, "devices.override {}", ShowRule(rule)),
            Step::NamePattern(words) => write!(f, "name pattern \"{}\"", words.join(" … ")),
            Step::TypeWord(word) => write!(f, "type word \"{word}\" in the name"),
            Step::PcLayout => write!(f, "PC keyboard, by pc_layout"),
        }
    }
}

/// Steps 2 to 4: the type the device layer finds, which becomes
/// [`cabbie_core::DeviceInfo::detected`], and the step that found it.
/// `None` with [`Step::PcLayout`] is a PC keyboard.
pub fn detect(facts: &DeviceFacts, rules: &DeviceRules) -> (Option<KbType>, Step) {
    if let Some(o) = rules.overrides().iter().find(|o| matches(&o.device, facts)) {
        return (Some(o.kbtype), Step::Override(o.device.clone()));
    }
    let lower = facts.name.to_lowercase();
    for &(kbtype, patterns) in PATTERNS {
        if let Some(&p) = patterns.iter().find(|p| pattern_matches(p, &lower)) {
            return found(kbtype, Step::NamePattern(p));
        }
    }
    for &(word, kbtype) in TYPE_WORDS {
        if lower.contains(word) {
            return found(kbtype, Step::TypeWord(word));
        }
    }
    (None, Step::PcLayout)
}

/// A hit at step 3 or 4: a PC keyboard (`None`) is decided by `pc_layout`.
fn found(kbtype: Option<KbType>, step: Step) -> (Option<KbType>, Step) {
    match kbtype {
        Some(_) => (kbtype, step),
        None => (None, Step::PcLayout),
    }
}

/// The whole order: the type the engine will use for this device, and the
/// step that decided it.
pub fn resolve(facts: &DeviceFacts, rules: &DeviceRules, settings: &Settings) -> (KbType, Step) {
    let (detected, step) = detect(facts, rules);
    let kbtype = resolve_kbtype(settings, detected);
    if settings.kbtype_override.forced().is_some() {
        (kbtype, Step::Forced)
    } else {
        (kbtype, step)
    }
}

#[cfg(test)]
mod names;
#[cfg(test)]
mod tests;
