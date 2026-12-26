//! Role tables (keys.md, Roles): which physical modifier key carries which
//! role, per keyboard type, context and `multi_lang`, and what each role
//! emits when nothing remaps it.
//!
//! - Roles exist only in `gui` and `terminal`. In `remote` every key has
//!   no role, so modifier keys pass through as themselves.
//! - With `multi_lang` off, the right-hand roles act like the left-hand
//!   ones: a right key matches either-side rows (`Cmd-C`) and right-only
//!   rows (`RCmd-C`).
//! - With `multi_lang` on, right Option and right Cmd are their own roles
//!   ([`Assignment::exclusive`]): they match only `ROption`/`RCmd` rows, so
//!   an unmapped Right Alt combo reaches the app as AltGr. The Right Alt key
//!   is right Option on every keyboard type (keys.md: "Right Option stays
//!   Right Alt"). The inventory's other `multi_lang` quirks (gap G11) are an
//!   intentional divergence and are not ported.
//! - Right Option emits Right Alt whatever `multi_lang` is, so a layout
//!   with a level-3 shift on Right Alt gets AltGr from it (gap G2). Every
//!   other right-hand role emits what its left-hand form does, except
//!   right Shift, which emits itself.
//! - Physical Ctrl emits Super in GUI apps and Ctrl in terminals.

#[cfg(test)]
mod tests;

use cabbie_config::settings::PcLayout;
use cabbie_config::{Context, KbType, Key, OutputMod, Role, Settings};

/// A role without its side: what `Cmd`, `LCmd` and `RCmd` share.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Base {
    Cmd,
    Option,
    Ctrl,
    Shift,
    Fn,
}

impl Base {
    /// Every base, in the order roles are written.
    pub const ALL: [Base; 5] = [Base::Cmd, Base::Option, Base::Ctrl, Base::Shift, Base::Fn];

    /// The role form that names this base on `hand`, or on either hand.
    /// Fn has no sided forms, so its forms are all `Fn`.
    pub const fn role(self, hand: Option<Hand>) -> Role {
        use Hand::{Left, Right};
        match (self, hand) {
            (Base::Cmd, None) => Role::Cmd,
            (Base::Cmd, Some(Left)) => Role::LCmd,
            (Base::Cmd, Some(Right)) => Role::RCmd,
            (Base::Option, None) => Role::Option,
            (Base::Option, Some(Left)) => Role::LOption,
            (Base::Option, Some(Right)) => Role::ROption,
            (Base::Ctrl, None) => Role::Ctrl,
            (Base::Ctrl, Some(Left)) => Role::LCtrl,
            (Base::Ctrl, Some(Right)) => Role::RCtrl,
            (Base::Shift, None) => Role::Shift,
            (Base::Shift, Some(Left)) => Role::LShift,
            (Base::Shift, Some(Right)) => Role::RShift,
            (Base::Fn, _) => Role::Fn,
        }
    }

    /// The base of any role form.
    pub const fn of(role: Role) -> Base {
        match role.base() {
            Role::Cmd => Base::Cmd,
            Role::Option => Base::Option,
            Role::Ctrl => Base::Ctrl,
            Role::Shift => Base::Shift,
            _ => Base::Fn,
        }
    }
}

/// Which key of a pair.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Hand {
    Left,
    Right,
}

/// The role a held key carries.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Assignment {
    pub base: Base,
    pub hand: Hand,
    /// A right-hand role that is its own role (`multi_lang` on): it matches
    /// only rows that name its right-hand form.
    pub exclusive: bool,
}

impl Assignment {
    const fn new(base: Base, hand: Hand) -> Self {
        Assignment {
            base,
            hand,
            exclusive: false,
        }
    }

    /// The assignment of a role named by a modmap target (`Cmd`, `RCmd`,
    /// …). An either-side form is the left key; under `multi_lang` right
    /// Option and right Cmd are their own roles.
    pub fn for_role(role: Role, multi_lang: bool) -> Self {
        use cabbie_config::chord::Side;
        let hand = match role.side() {
            Side::Right => Hand::Right,
            Side::Left | Side::Either => Hand::Left,
        };
        Assignment::new(Base::of(role), hand).with_multi_lang(multi_lang)
    }

    fn with_multi_lang(mut self, multi_lang: bool) -> Self {
        self.exclusive =
            multi_lang && self.hand == Hand::Right && matches!(self.base, Base::Cmd | Base::Option);
        self
    }

    /// What the role emits when nothing remaps it, in `context`. `None`
    /// for Fn, which emits nothing, and in `remote`, where roles are off.
    pub fn default_output(self, context: Context) -> Option<Key> {
        match (self.base, self.hand, context) {
            (_, _, Context::Remote) | (Base::Fn, _, _) => None,
            (Base::Cmd, _, _) => Some(Key::LEFTCTRL),
            (Base::Option, Hand::Left, _) => Some(Key::LEFTALT),
            (Base::Option, Hand::Right, _) => Some(Key::RIGHTALT),
            (Base::Ctrl, _, Context::Gui) => Some(Key::LEFTMETA),
            (Base::Ctrl, _, Context::Terminal) => Some(Key::LEFTCTRL),
            (Base::Shift, Hand::Left, _) => Some(Key::LEFTSHIFT),
            (Base::Shift, Hand::Right, _) => Some(Key::RIGHTSHIFT),
        }
    }
}

/// The tables, written with short names.
mod tables {
    use super::{Base, Hand, KbType, Key};
    use Base::{Cmd, Ctrl, Option as Opt, Shift};
    use Hand::{Left as L, Right as R};

    pub(super) type Table = [(Key, Base, Hand)];

    pub(super) const SHIFTS: [(Key, Base, Hand); 2] =
        [(Key::LEFTSHIFT, Shift, L), (Key::RIGHTSHIFT, Shift, R)];

    const APPLE: [(Key, Base, Hand); 6] = [
        (Key::LEFTMETA, Cmd, L),
        (Key::RIGHTMETA, Cmd, R),
        (Key::LEFTALT, Opt, L),
        (Key::RIGHTALT, Opt, R),
        (Key::LEFTCTRL, Ctrl, L),
        (Key::RIGHTCTRL, Ctrl, R),
    ];

    const WINDOWS: [(Key, Base, Hand); 6] = [
        (Key::LEFTALT, Cmd, L),
        (Key::RIGHTALT, Cmd, R),
        (Key::LEFTMETA, Opt, L),
        (Key::RIGHTMETA, Opt, R),
        (Key::LEFTCTRL, Ctrl, L),
        (Key::RIGHTCTRL, Ctrl, R),
    ];

    const IBM_GUI: [(Key, Base, Hand); 5] = [
        (Key::CAPSLOCK, Ctrl, L),
        (Key::LEFTCTRL, Opt, L),
        (Key::LEFTALT, Cmd, L),
        (Key::RIGHTALT, Cmd, R),
        (Key::RIGHTCTRL, Opt, R),
    ];

    const IBM_TERMINAL: [(Key, Base, Hand); 5] = [
        (Key::CAPSLOCK, Opt, L),
        (Key::LEFTCTRL, Ctrl, L),
        (Key::LEFTALT, Cmd, L),
        (Key::RIGHTALT, Cmd, R),
        (Key::RIGHTCTRL, Opt, R),
    ];

    const CHROMEBOOK_GUI: [(Key, Base, Hand); 5] = [
        (Key::LEFTMETA, Ctrl, L),
        (Key::LEFTCTRL, Opt, L),
        (Key::LEFTALT, Cmd, L),
        (Key::RIGHTALT, Cmd, R),
        (Key::RIGHTCTRL, Opt, R),
    ];

    const CHROMEBOOK_TERMINAL: [(Key, Base, Hand); 5] = [
        (Key::LEFTMETA, Opt, L),
        (Key::LEFTCTRL, Ctrl, L),
        (Key::LEFTALT, Cmd, L),
        (Key::RIGHTALT, Cmd, R),
        (Key::RIGHTCTRL, Opt, R),
    ];

    /// The modifier-key rows of a type's table in a context with roles. Shift
    /// and Fn are the same on every type.
    pub(super) fn table(kbtype: KbType, terminal: bool) -> &'static Table {
        match (kbtype, terminal) {
            (KbType::Apple, _) => &APPLE,
            (KbType::Windows, _) => &WINDOWS,
            (KbType::Ibm, false) => &IBM_GUI,
            (KbType::Ibm, true) => &IBM_TERMINAL,
            (KbType::Chromebook, false) => &CHROMEBOOK_GUI,
            (KbType::Chromebook, true) => &CHROMEBOOK_TERMINAL,
        }
    }
}

use tables::{SHIFTS, table};

/// The role physical `key` carries on a `kbtype` keyboard in `context`, or
/// `None` when it has none (every key in `remote`; non-modifier keys; and
/// modifier keys the type leaves out, such as Left Meta on IBM keyboards,
/// which then pass through as themselves).
pub fn role_of(kbtype: KbType, context: Context, multi_lang: bool, key: Key) -> Option<Assignment> {
    if context == Context::Remote {
        return None;
    }
    if multi_lang && key == Key::RIGHTALT {
        return Some(Assignment::new(Base::Option, Hand::Right).with_multi_lang(true));
    }
    if key == Key::FN {
        return Some(Assignment::new(Base::Fn, Hand::Left));
    }
    table(kbtype, context == Context::Terminal)
        .iter()
        .chain(&SHIFTS)
        .find(|&&(k, _, _)| k == key)
        .map(|&(_, base, hand)| Assignment::new(base, hand).with_multi_lang(multi_lang))
}

/// The eight modifier keys. A modifier key with no role is a raw key: it
/// passes through as itself and matches `Raw…` tokens.
pub const MODIFIER_KEYS: [Key; 8] = cabbie_config::ModTarget::RAW_KEYS;

/// Whether `key` is one of the eight modifier keys.
pub fn is_modifier(key: Key) -> bool {
    MODIFIER_KEYS.contains(&key)
}

/// The raw token a modifier key matches: `RawCtrl` for either Ctrl key,
/// `RawAlt` for either Alt key (Right Alt included), and so on.
pub fn raw_mod(key: Key) -> Option<OutputMod> {
    match key {
        Key::LEFTCTRL | Key::RIGHTCTRL => Some(OutputMod::Ctrl),
        Key::LEFTALT | Key::RIGHTALT => Some(OutputMod::Alt),
        Key::LEFTSHIFT | Key::RIGHTSHIFT => Some(OutputMod::Shift),
        Key::LEFTMETA | Key::RIGHTMETA => Some(OutputMod::Super),
        _ => None,
    }
}

/// The key an output modifier is emitted as.
pub const fn mod_key(m: OutputMod) -> Key {
    match m {
        OutputMod::Ctrl => Key::LEFTCTRL,
        OutputMod::Alt => Key::LEFTALT,
        OutputMod::Shift => Key::LEFTSHIFT,
        OutputMod::Super => Key::LEFTMETA,
        OutputMod::AltGr => Key::RIGHTALT,
    }
}

/// The output modifier a modifier key reads as: either Ctrl key is
/// `Ctrl`, Right Alt is `AltGr`, and so on.
pub fn output_mod(key: Key) -> Option<OutputMod> {
    match key {
        Key::RIGHTALT => Some(OutputMod::AltGr),
        k => raw_mod(k),
    }
}

/// The type of a PC keyboard (one no rule or name identifies): `apple`
/// under `pc_layout = "label"`, `windows` under `"position"`.
pub const fn pc_kbtype(layout: PcLayout) -> KbType {
    match layout {
        PcLayout::Label => KbType::Apple,
        PcLayout::Position => KbType::Windows,
    }
}

/// A device's keyboard type (keys.md, Devices): a forced
/// `kbtype_override` first, then `detected` (what `devices.override`, the
/// shipped name patterns or a type word in the name found; resolving those
/// is the device layer's job), and otherwise a PC keyboard through
/// [`pc_kbtype`].
pub fn resolve_kbtype(settings: &Settings, detected: Option<KbType>) -> KbType {
    settings
        .kbtype_override
        .forced()
        .or(detected)
        .unwrap_or(pc_kbtype(settings.pc_layout))
}
