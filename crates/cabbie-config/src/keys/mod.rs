//! Linux evdev key names and codes.
//!
//! Names are the kernel's `KEY_*` names without the prefix (`ESC`, `A`,
//! `LEFTBRACE`). Lookup by name is ASCII case-insensitive, so config files
//! may write `Enter` or `Comma`. The engine and device crates use [`Key`] as
//! their key type.

mod table;

#[cfg(test)]
mod tests;

use std::fmt;

use table::{ALIASES, KEYS};

/// A Linux evdev key code that has a `KEY_*` name.
///
/// Only codes from the kernel table can be constructed, so every `Key` has a
/// name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key(u16);

impl Key {
    pub const ESC: Key = Key(1);
    pub const BACKSPACE: Key = Key(14);
    pub const TAB: Key = Key(15);
    pub const ENTER: Key = Key(28);
    pub const LEFTCTRL: Key = Key(29);
    pub const LEFTSHIFT: Key = Key(42);
    pub const RIGHTSHIFT: Key = Key(54);
    pub const LEFTALT: Key = Key(56);
    pub const SPACE: Key = Key(57);
    pub const CAPSLOCK: Key = Key(58);
    pub const NUMLOCK: Key = Key(69);
    pub const RIGHTCTRL: Key = Key(97);
    pub const SYSRQ: Key = Key(99);
    pub const RIGHTALT: Key = Key(100);
    pub const LEFTMETA: Key = Key(125);
    pub const RIGHTMETA: Key = Key(126);
    pub const F15: Key = Key(185);
    pub const F16: Key = Key(186);
    pub const PRINT: Key = Key(210);
    pub const FN: Key = Key(464);
    pub const U: Key = Key(22);

    /// The key with this code, if the kernel names it.
    pub fn from_code(code: u16) -> Option<Key> {
        KEYS.binary_search_by_key(&code, |&(_, c)| c)
            .ok()
            .map(|_| Key(code))
    }

    /// The key with this name (without `KEY_`), ignoring ASCII case.
    /// Kernel aliases such as `SCREENLOCK` resolve to their canonical key.
    pub fn from_name(name: &str) -> Option<Key> {
        let canonical = ALIASES
            .iter()
            .find(|(alias, _)| alias.eq_ignore_ascii_case(name))
            .map_or(name, |&(_, target)| target);
        KEYS.iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(canonical))
            .map(|&(_, code)| Key(code))
    }

    /// The kernel code.
    pub const fn code(self) -> u16 {
        self.0
    }

    /// The canonical kernel name, without `KEY_`, in upper case.
    pub fn name(self) -> &'static str {
        let i = KEYS
            .binary_search_by_key(&self.0, |&(_, c)| c)
            .expect("every Key is constructed from the table");
        KEYS[i].0
    }

    /// Every named key, in code order.
    pub fn all() -> impl Iterator<Item = Key> {
        KEYS.iter().map(|&(_, code)| Key(code))
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Key({}={})", self.name(), self.0)
    }
}
