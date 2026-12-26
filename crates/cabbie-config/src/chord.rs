//! Chord syntax: `Shift-Cmd-T` on the input side, `Ctrl-Shift-T` on the
//! output side.
//!
//! A chord is modifier names and a key name joined by `-`. The key comes
//! last; the modifiers may come in any order, but none may repeat. Modifier
//! and key names ignore ASCII case. The input (left) side uses roles; the
//! output (right) side uses output modifiers.
//!
//! Each modifier role comes in three forms: `Cmd` matches either Cmd key,
//! `LCmd` only the left one and `RCmd` only the right one (likewise Option,
//! Ctrl and Shift). A combo names at most one form of each role.
//!
//! The left side may also name raw modifier keys: `RawCtrl`, `RawAlt`,
//! `RawShift` and `RawSuper` match a modifier key that a modmap keeps out
//! of the role system (`{ raw = "LEFTCTRL" }`, inventory gap G3), either
//! side of the pair. A raw token is held exactly like a role: a combo
//! matches only when the raw keys held are exactly the ones it names.

mod parse;
#[cfg(test)]
mod tests;

use std::fmt;

pub(crate) use parse::RAW_PREFIX;
pub use parse::raw_mod;

use crate::keys::Key;

named_enum! {
    /// What a physical modifier key means, in Mac terms (keys.md, Roles).
    pub enum Role {
        Cmd = "Cmd",
        Option = "Option",
        Ctrl = "Ctrl",
        Shift = "Shift",
        Fn = "Fn",
        LCmd = "LCmd",
        LOption = "LOption",
        LCtrl = "LCtrl",
        LShift = "LShift",
        RCmd = "RCmd",
        ROption = "ROption",
        RCtrl = "RCtrl",
        RShift = "RShift",
    }
}

named_set! {
    /// A set of held roles.
    pub struct Roles(u16) of Role;
}

/// Which physical key of a pair a role form names.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    Either,
    Left,
    Right,
}

impl Role {
    /// The either-side form: `Cmd` for `Cmd`, `LCmd` and `RCmd`.
    pub const fn base(self) -> Role {
        match self {
            Role::LCmd | Role::RCmd => Role::Cmd,
            Role::LOption | Role::ROption => Role::Option,
            Role::LCtrl | Role::RCtrl => Role::Ctrl,
            Role::LShift | Role::RShift => Role::Shift,
            other => other,
        }
    }

    /// Which key of the pair this form names.
    pub const fn side(self) -> Side {
        match self {
            Role::LCmd | Role::LOption | Role::LCtrl | Role::LShift => Side::Left,
            Role::RCmd | Role::ROption | Role::RCtrl | Role::RShift => Side::Right,
            _ => Side::Either,
        }
    }
}

named_enum! {
    /// A Linux modifier that an action can emit.
    pub enum OutputMod {
        Ctrl = "Ctrl",
        Alt = "Alt",
        Shift = "Shift",
        Super = "Super",
        AltGr = "AltGr",
    }
}

named_set! {
    /// A set of output modifiers.
    pub struct Mods(u8) of OutputMod;
}

/// The left-hand side of a keymap entry: held roles, held raw modifier
/// keys, and a key.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct InputCombo {
    pub roles: Roles,
    /// Raw modifier keys (`RawCtrl` …), as the output modifier each key is.
    /// Never holds `AltGr`.
    pub raw: Mods,
    pub key: Key,
}

impl InputCombo {
    /// The combo of `key` with nothing held.
    pub const fn bare(key: Key) -> Self {
        InputCombo {
            roles: Roles::EMPTY,
            raw: Mods::EMPTY,
            key,
        }
    }
}

/// An emitted chord: output modifiers plus a key.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct OutputChord {
    pub mods: Mods,
    pub key: Key,
}

/// Why a chord string was rejected, and where in the string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChordError {
    /// Byte offset of the offending name within the chord string.
    pub offset: usize,
    reason: String,
}

impl ChordError {
    fn new(offset: usize, reason: String) -> Self {
        ChordError { offset, reason }
    }
}

impl fmt::Display for ChordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

impl std::error::Error for ChordError {}

/// Parses a key name, with a hint for the `KEY_` prefix.
pub fn parse_key(name: &str) -> Result<Key, ChordError> {
    Key::from_name(name).ok_or_else(|| ChordError::new(0, unknown_key(name)))
}

fn unknown_key(name: &str) -> String {
    let upper = name.to_ascii_uppercase();
    match upper.strip_prefix("KEY_") {
        Some(rest) if Key::from_name(rest).is_some() => {
            format!("unknown key `{name}`; write key names without `KEY_`, as `{rest}`")
        }
        _ => format!("unknown key `{name}`"),
    }
}

fn write_chord<T: fmt::Display>(
    f: &mut fmt::Formatter<'_>,
    mods: impl Iterator<Item = T>,
    key: Key,
) -> fmt::Result {
    for m in mods {
        write!(f, "{m}-")?;
    }
    write!(f, "{key}")
}

impl fmt::Display for InputCombo {
    /// Canonical form: roles in declaration order, then raw tokens, then
    /// the key name.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for r in self.roles.iter() {
            write!(f, "{r}-")?;
        }
        for m in self.raw.iter() {
            write!(f, "{RAW_PREFIX}{m}-")?;
        }
        write!(f, "{}", self.key)
    }
}

impl fmt::Display for OutputChord {
    /// Canonical form: modifiers in declaration order, then the key name.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_chord(f, self.mods.iter(), self.key)
    }
}
