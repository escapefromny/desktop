//! Keys held down on the input side, and how the held roles match the
//! left side of keymap entries.
//!
//! A row names, for each base role, nothing, the either-side form (`Cmd`),
//! the left form (`LCmd`) or the right form (`RCmd`). Against the held keys
//! of one base:
//!
//! - nothing matches when no key of that base is held;
//! - `Cmd` matches when a left key or a shared right key is held and no
//!   exclusive right key (`multi_lang`) is;
//! - `LCmd` matches when only left keys are held;
//! - `RCmd` matches when only right keys (shared or exclusive) are held.
//!
//! Raw tokens must equal the held raw keys exactly. When several rows of
//! one keymap match, a sided row beats an either-side row (bases compared
//! in the order Cmd, Option, Ctrl, Shift, Fn); across keymaps, the first
//! keymap with any matching row wins.

use std::time::Instant;

use cabbie_config::{InputCombo, Key, Mods, Multipurpose, Roles};

use super::mods::ModKeys;
use crate::DeviceId;
use crate::roles::{Assignment, Base, Hand, raw_mod};

/// What a held input key turned into.
#[derive(Clone, Copy, Debug)]
pub(crate) enum HeldAs {
    /// A role key. `used` once a non-modifier key went down while it was
    /// held; `resumed` once its default output has been emitted; `binds`
    /// while it holds a `bind` action's modifiers down (keys.md, Bound
    /// output).
    Role {
        role: Assignment,
        used: bool,
        resumed: bool,
        binds: bool,
    },
    /// A modifier key with no role, down on the output as `key`.
    Raw { key: Key },
    /// A non-modifier key: `Some(out)` when it went out through role
    /// defaults and `out` is down, `None` when an action consumed it.
    /// `repeating` once its input repeated, until another key goes down
    /// (only the last key pressed repeats).
    Key { out: Option<Key>, repeating: bool },
    /// A non-modifier key (`key`, after modmaps) whose action is a single
    /// chord: `out` stays down with exactly `mods` while it is held
    /// (keys.md, Key repeat). `repeating` once its input repeated.
    Chord {
        key: Key,
        out: Key,
        mods: ModKeys,
        repeating: bool,
    },
    /// A tap-and-hold key of modmap number `modmap` that has not resolved
    /// yet.
    Pending { mp: Multipurpose, modmap: usize },
}

impl HeldAs {
    /// A non-modifier key just pressed, down on the output as `out`.
    pub(crate) fn key(out: Option<Key>) -> HeldAs {
        HeldAs::Key {
            out,
            repeating: false,
        }
    }

    /// A role key just pressed: suspended, unused, binding nothing.
    pub(crate) fn role(role: Assignment) -> HeldAs {
        HeldAs::Role {
            role,
            used: false,
            resumed: false,
            binds: false,
        }
    }
}

/// One physical key that is down.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Held {
    pub(crate) device: DeviceId,
    pub(crate) key: Key,
    pub(crate) since: Instant,
    pub(crate) what: HeldAs,
}

/// The held roles and raw keys, merged across devices.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) struct Mask {
    /// Bit per [`Base`]: a left key is held.
    left: u8,
    /// A right key that acts like the left one is held.
    right: u8,
    /// An exclusive right key is held.
    right_own: u8,
    pub(crate) raw: Mods,
}

impl Mask {
    pub(crate) fn of(held: &[Held]) -> Mask {
        let mut m = Mask::default();
        for h in held {
            match h.what {
                HeldAs::Role { role, .. } => m.add(role),
                HeldAs::Raw { key } => {
                    if let Some(r) = raw_mod(key) {
                        m.raw.insert(r);
                    }
                }
                _ => {}
            }
        }
        m
    }

    pub(crate) fn add(&mut self, role: Assignment) {
        let bit = 1 << role.base as u8;
        match (role.hand, role.exclusive) {
            (Hand::Left, _) => self.left |= bit,
            (Hand::Right, false) => self.right |= bit,
            (Hand::Right, true) => self.right_own |= bit,
        }
    }

    /// The row forms that can match base `b`, most specific first. `None`
    /// in the list means "the row names nothing of this base".
    fn options(&self, b: Base) -> ([Option<Option<Hand>>; 2], usize) {
        let bit = 1 << b as u8;
        let (l, r, own) = (
            self.left & bit != 0,
            self.right & bit != 0,
            self.right_own & bit != 0,
        );
        // Outer None: the row does not name this base. Inner None: the
        // either-side form.
        let named = |h: Option<Hand>| Some(h);
        match (l, r, own) {
            (false, false, false) => ([None, None], 1),
            (true, false, false) if b == Base::Fn => ([named(None), None], 1),
            (true, false, false) => ([named(Some(Hand::Left)), named(None)], 2),
            (false, true, false) => ([named(Some(Hand::Right)), named(None)], 2),
            (false, _, true) => ([named(Some(Hand::Right)), None], 1),
            (true, true, false) => ([named(None), None], 1),
            (true, _, true) => ([None, None], 0),
        }
    }

    /// The combos of `key` that the held keys match, most specific first,
    /// written into `out`; returns how many. At most 16.
    pub(crate) fn candidates(&self, key: Key, out: &mut [InputCombo; 16]) -> usize {
        let opts = Base::ALL.map(|b| self.options(b));
        if opts.iter().any(|&(_, n)| n == 0) {
            return 0;
        }
        let mut digits = [0usize; 5];
        let mut count = 0;
        loop {
            let mut roles = Roles::EMPTY;
            for (i, &b) in Base::ALL.iter().enumerate() {
                if let Some(hand) = opts[i].0[digits[i]] {
                    roles.insert(b.role(hand));
                }
            }
            out[count] = InputCombo {
                roles,
                raw: self.raw,
                key,
            };
            count += 1;
            // Advance the mixed-radix counter, last base fastest.
            let mut i = 5;
            loop {
                if i == 0 {
                    return count;
                }
                i -= 1;
                digits[i] += 1;
                if digits[i] < opts[i].1 {
                    break;
                }
                digits[i] = 0;
            }
        }
    }

    /// The held keys as one combo in Mac terms, for messages: a left key
    /// is written in its either-side form (`Cmd`), a right key as `RCmd`.
    pub(crate) fn describe(&self, key: Key) -> InputCombo {
        let mut roles = Roles::EMPTY;
        for b in Base::ALL {
            let bit = 1 << b as u8;
            if self.left & bit != 0 {
                roles.insert(b.role(None));
            } else if (self.right | self.right_own) & bit != 0 {
                roles.insert(b.role(Some(Hand::Right)));
            }
        }
        InputCombo {
            roles,
            raw: self.raw,
            key,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(base: Base, hand: Hand, exclusive: bool) -> Assignment {
        Assignment {
            base,
            hand,
            exclusive,
        }
    }

    fn a() -> Key {
        Key::from_name("A").unwrap()
    }

    fn texts(m: &Mask) -> Vec<String> {
        let mut out = [InputCombo::bare(a()); 16];
        let n = m.candidates(a(), &mut out);
        out[..n].iter().map(|c| c.to_string()).collect()
    }

    #[test]
    fn nothing_held_is_the_bare_key() {
        assert_eq!(texts(&Mask::default()), ["A"]);
    }

    #[test]
    fn sided_forms_come_before_either_side_forms() {
        let mut m = Mask::default();
        m.add(role(Base::Cmd, Hand::Left, false));
        assert_eq!(texts(&m), ["LCmd-A", "Cmd-A"]);
        let mut m = Mask::default();
        m.add(role(Base::Cmd, Hand::Right, false));
        assert_eq!(texts(&m), ["RCmd-A", "Cmd-A"]);
    }

    #[test]
    fn an_exclusive_right_key_matches_only_right_rows() {
        let mut m = Mask::default();
        m.add(role(Base::Option, Hand::Right, true));
        assert_eq!(texts(&m), ["ROption-A"]);
        // With the left key held too, no row can match.
        m.add(role(Base::Option, Hand::Left, false));
        assert!(texts(&m).is_empty());
    }

    #[test]
    fn both_keys_of_a_pair_match_only_either_side() {
        let mut m = Mask::default();
        m.add(role(Base::Shift, Hand::Left, false));
        m.add(role(Base::Shift, Hand::Right, false));
        assert_eq!(texts(&m), ["Shift-A"]);
    }

    #[test]
    fn every_base_held_gives_at_most_sixteen() {
        let mut m = Mask::default();
        for b in Base::ALL {
            m.add(role(b, Hand::Left, false));
        }
        let all = texts(&m);
        assert_eq!(all.len(), 16, "Fn has one form, the others two");
        assert_eq!(all[0], "Fn-LCmd-LOption-LCtrl-LShift-A");
        assert_eq!(all[15], "Cmd-Option-Ctrl-Shift-Fn-A");
    }

    #[test]
    fn raw_keys_ride_along_exactly() {
        let mut m = Mask::default();
        m.raw.insert(cabbie_config::OutputMod::Ctrl);
        assert_eq!(texts(&m), ["RawCtrl-A"]);
        assert_eq!(m.describe(a()).to_string(), "RawCtrl-A");
    }
}
