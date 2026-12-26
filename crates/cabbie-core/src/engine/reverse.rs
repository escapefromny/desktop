//! Hooks for the reverse lookup ([`crate::reverse`]): reading what it
//! needs from a live engine without touching it, and which keys the
//! modmaps let a keyboard type.

use cabbie_config::{Key, ModTarget, ModmapKind};

use super::{DeviceId, DeviceInfo, Engine};
use crate::output::Pressed;
use crate::reverse::Live;
use crate::roles::{is_modifier, role_of};

impl Engine {
    /// What [`crate::reverse::display_chords`] needs from this engine, as
    /// it is now, for keyboard `device` (the one `Status()` treats as
    /// current). A device that is not added, or `None`, means no keyboard.
    /// Reads only: nothing about the engine changes. [`Live::enabled`] is
    /// true; the daemon, which owns that switch, sets it.
    pub fn reverse_live(&self, device: Option<DeviceId>) -> Live {
        let keyboard = device
            .and_then(|id| self.devices.iter().find(|d| d.id == id))
            .map(|d| d.info.clone());
        Live {
            enabled: true,
            screen_focus: self.screen_focus,
            config: self.config.clone(),
            features: self.features,
            settings: self.settings,
            state: self.state.clone(),
            focus_wm_class: self.focus.wm_class.clone(),
            env: self.env.clone(),
            numlock: self.numlock,
            capslock: self.capslock,
            ibus: self.ibus,
            keyboard,
        }
    }

    /// The keys a keyboard can bring to the keymaps on `device`, in code
    /// order: every key some physical key turns into after the modmaps
    /// that apply now (itself when none maps it; a tap-and-hold key's
    /// tap), except modifier keys, Fn and keys that carry a role here,
    /// which the role tables take. F15 and F16 never reach a modmap
    /// (`fixed`), so they make nothing.
    pub(crate) fn reachable_keys(&self, device: DeviceId) -> Vec<Key> {
        let Some(dev) = self.device_index(device) else {
            return Vec::new();
        };
        let mut reach = Pressed::default();
        for physical in Key::all().filter(|&k| k != Key::F15 && k != Key::F16) {
            let target = match self.modmap_for(dev, physical) {
                None => Some(physical),
                Some(m) => match self.config.modmaps()[m].kind() {
                    ModmapKind::Plain(map) => match map[&physical] {
                        ModTarget::Key(k) => Some(k),
                        ModTarget::Role(_) | ModTarget::Raw(_) => None,
                    },
                    ModmapKind::Multipurpose(map) => Some(map[&physical].tap),
                },
            };
            if let Some(k) = target {
                reach.set(k, true);
            }
        }
        let kbtype = self.devices[dev].kbtype;
        let multi_lang = self.settings.multi_lang;
        reach
            .iter()
            .filter(|&k| {
                !is_modifier(k)
                    && k != Key::FN
                    && role_of(kbtype, self.context, multi_lang, k).is_none()
            })
            .collect()
    }
}

/// The keyboard assumed when none is grabbed: a PC keyboard with no name,
/// which `pc_layout` types, as a keyboard nothing identifies would be.
pub(crate) fn no_keyboard() -> DeviceInfo {
    DeviceInfo {
        name: String::new(),
        detected: None,
        keypad_excluded: false,
    }
}
