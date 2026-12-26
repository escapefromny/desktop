//! Device classification (keys.md, Devices): keyboard, pointer, virtual or
//! ignored, and what cabbie does with each.
//!
//! The order of the checks:
//!
//! 1. cabbie's own outputs are never touched, whatever the rules say;
//! 2. in test mode, a device whose name lacks the test prefix is ignored;
//! 3. an exclude rule wins over everything else;
//! 4. a virtual device is left alone unless an include rule names it;
//! 5. a keyboard that also reports touch axes is watched like a pointer,
//!    not grabbed, unless an include rule names it: cabbie cannot forward
//!    touch events, so a grab would leave its touch surface dead;
//! 6. a keyboard is grabbed (with its pointer events forwarded if it also
//!    reports `EV_REL`: a combo receiver);
//! 7. a pointer is watched, never grabbed;
//! 8. anything else is ignored.

use std::fmt;

use cabbie_config::{DeviceMatch, DeviceRules};

use crate::facts::DeviceFacts;
use crate::is_virtual;
use crate::mode::Mode;
use crate::rules::{ShowRule, first_match};

/// A device's class, as `cabbie devices` and the D-Bus `Status` name it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Class {
    Keyboard,
    Pointer,
    Virtual,
    Ignored,
}

impl Class {
    pub const fn name(self) -> &'static str {
        match self {
            Class::Keyboard => "keyboard",
            Class::Pointer => "pointer",
            Class::Virtual => "virtual",
            Class::Ignored => "ignored",
        }
    }
}

/// What cabbie does with a device.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Handling {
    /// Grab it and feed its keys to the engine. With `forward_pointer`,
    /// its pointer events go out unchanged on cabbie's output pointer.
    Grab { forward_pointer: bool },
    /// Read it without grabbing, as pointer activity.
    Watch,
    /// Never open it.
    Leave,
}

/// Why a device was classified the way it was.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Reason {
    OwnOutput,
    NotUnderTestPrefix,
    Excluded(DeviceMatch),
    /// Virtual; `bus` is true when the bus type said so, false when only
    /// the sysfs path (a uinput device's) did.
    Virtual {
        bus: bool,
    },
    IncludedVirtual(DeviceMatch),
    Keyboard,
    ComboReceiver,
    /// A keyboard with touch axes on the same device, watched.
    TouchKeyboard,
    /// A keyboard with touch axes that an include rule names.
    IncludedTouchKeyboard(DeviceMatch),
    Pointer,
    NotInput,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reason::OwnOutput => write!(f, "cabbie's own output device; never grabbed"),
            Reason::NotUnderTestPrefix => {
                write!(f, "test mode: not a device this test created; never opened")
            }
            Reason::Excluded(rule) => write!(f, "excluded by rule {}", ShowRule(rule)),
            Reason::Virtual { bus: true } => write!(
                f,
                "virtual device (bus BUS_VIRTUAL); grabbed only if an include rule names it"
            ),
            Reason::Virtual { bus: false } => write!(
                f,
                "virtual device (uinput: sysfs path under /devices/virtual/input/); grabbed only if an include rule names it"
            ),
            Reason::IncludedVirtual(rule) => {
                write!(f, "virtual, included by rule {}", ShowRule(rule))
            }
            Reason::Keyboard => write!(f, "reports EV_KEY with letter keys and KEY_ENTER"),
            Reason::ComboReceiver => write!(
                f,
                "keyboard that also reports EV_REL; its pointer events are forwarded on cabbie's pointer"
            ),
            Reason::TouchKeyboard => write!(
                f,
                "keyboard with touch axes, which cabbie cannot forward; watched like a pointer, not grabbed, unless an include rule names it"
            ),
            Reason::IncludedTouchKeyboard(rule) => write!(
                f,
                "keyboard with touch axes, included by rule {}; its touch events are dropped while grabbed",
                ShowRule(rule)
            ),
            Reason::Pointer => write!(f, "reports EV_REL or touch axes; watched, never grabbed"),
            Reason::NotInput => write!(f, "no letter keys with KEY_ENTER, and no pointer axes"),
        }
    }
}

/// The classification of one device.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Classified {
    pub class: Class,
    pub handling: Handling,
    pub reason: Reason,
}

impl Classified {
    fn new(class: Class, handling: Handling, reason: Reason) -> Self {
        Classified {
            class,
            handling,
            reason,
        }
    }
}

/// Classifies one device under `rules` in `mode`. Pure.
pub fn classify(facts: &DeviceFacts, rules: &DeviceRules, mode: &Mode) -> Classified {
    use Class::*;
    let leave = |class, reason| Classified::new(class, Handling::Leave, reason);
    if mode.is_own_output(&facts.name) {
        return leave(Virtual, Reason::OwnOutput);
    }
    if !mode.may_open(&facts.name) {
        return leave(Ignored, Reason::NotUnderTestPrefix);
    }
    if let Some(rule) = first_match(rules.exclude(), facts) {
        return leave(Ignored, Reason::Excluded(rule.clone()));
    }
    let keyboard = facts.caps.is_keyboard();
    let (rel, touch) = (facts.caps.has_rel(), facts.caps.has_touch());
    let virt = is_virtual(facts.bus, &facts.devpath);
    let included = first_match(rules.include(), facts);
    if virt && included.is_none() {
        let bus = facts.bus == crate::BUS_VIRTUAL;
        return leave(Virtual, Reason::Virtual { bus });
    }
    let (class, handling, reason) = match (keyboard, rel || touch) {
        // A grab would kill its touch surface: watched like a touchpad.
        (true, _) if touch && included.is_none() => {
            (Keyboard, Handling::Watch, Reason::TouchKeyboard)
        }
        (true, _) => {
            let reason = if rel {
                Reason::ComboReceiver
            } else {
                Reason::Keyboard
            };
            (
                Keyboard,
                Handling::Grab {
                    forward_pointer: rel,
                },
                reason,
            )
        }
        (false, true) => (Pointer, Handling::Watch, Reason::Pointer),
        (false, false) => (Ignored, Handling::Leave, Reason::NotInput),
    };
    let reason = match included {
        Some(rule) if handling != Handling::Leave && virt => Reason::IncludedVirtual(rule.clone()),
        Some(rule) if keyboard && touch => Reason::IncludedTouchKeyboard(rule.clone()),
        _ => reason,
    };
    Classified::new(class, handling, reason)
}

/// Reports whether the numpad modmaps skip this device
/// (`devices.keypad_exclude`).
pub fn keypad_excluded(facts: &DeviceFacts, rules: &DeviceRules) -> bool {
    first_match(rules.keypad_exclude(), facts).is_some()
}

#[cfg(test)]
mod rule_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod touch_tests;
