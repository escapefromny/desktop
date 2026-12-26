//! Hooks for `cabbie test` ([`crate::probe`]): holding roles and raw keys
//! directly, and pressing a key after modmaps, so a combo written in Mac
//! terms can be tried without knowing which physical keys make it.

use cabbie_config::{InputCombo, Key, OutputMod, Role};

use super::held::HeldAs;
use super::{DeviceId, Engine};
use crate::output::{KeyValue, Output, Source};
use crate::roles::{Assignment, mod_key};

/// The pseudo devices injected keys are held on, so they never collide
/// with a real key.
const ROLES: DeviceId = DeviceId(u32::MAX);
const RAW: DeviceId = DeviceId(u32::MAX - 1);

/// A pseudo key per role form, unique within one combo.
fn role_key(role: Role) -> Key {
    let name = match role {
        Role::Cmd | Role::LCmd => "LEFTMETA",
        Role::RCmd => "RIGHTMETA",
        Role::Option | Role::LOption => "LEFTALT",
        Role::ROption => "RIGHTALT",
        Role::Ctrl | Role::LCtrl => "LEFTCTRL",
        Role::RCtrl => "RIGHTCTRL",
        Role::Shift | Role::LShift => "LEFTSHIFT",
        Role::RShift => "RIGHTSHIFT",
        Role::Fn => "FN",
    };
    Key::from_name(name).expect("modifier keys are named")
}

/// The raw key a raw token is held as.
fn raw_key(m: OutputMod) -> Key {
    mod_key(m)
}

impl Engine {
    /// Holds the roles and raw keys `combo` names, as a keyboard would:
    /// roles suspended, raw keys down on the output. An either-side role is
    /// held as its left key; a right-hand role is exclusive under
    /// `multi_lang`, as the role tables make it.
    pub(crate) fn hold_combo(&mut self, combo: &InputCombo, out: &mut Output) {
        let now = self.now();
        for role in combo.roles.iter() {
            let what = HeldAs::role(Assignment::for_role(role, self.settings.multi_lang));
            self.held.push(super::held::Held {
                device: ROLES,
                key: role_key(role),
                since: now,
                what,
            });
        }
        for m in combo.raw.iter() {
            let key = raw_key(m);
            self.put(key, KeyValue::Press, Source::Passthrough, out);
            self.held.push(super::held::Held {
                device: RAW,
                key,
                since: now,
                what: HeldAs::Raw { key },
            });
        }
    }

    /// Releases what [`Engine::hold_combo`] held, last first.
    pub(crate) fn release_combo(&mut self, combo: &InputCombo, out: &mut Output) {
        for m in combo.raw.iter().collect::<Vec<_>>().into_iter().rev() {
            self.release(RAW, raw_key(m), true, out);
        }
        for role in combo.roles.iter().collect::<Vec<_>>().into_iter().rev() {
            self.release(ROLES, role_key(role), true, out);
        }
    }

    /// Presses and releases `key` on `device` as if a modmap had just
    /// produced it: no modmap applies, and no role table, so a modifier key
    /// is looked up like any other key.
    pub(crate) fn tap_after_modmaps(&mut self, device: DeviceId, key: Key, out: &mut Output) {
        let Some(dev) = self.device_index(device) else {
            return;
        };
        self.last_device = Some(device);
        self.resolve_holds(out);
        let now = self.now();
        self.key_down(dev, key, key, now, out);
        self.release(device, key, true, out);
    }
}
