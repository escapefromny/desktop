//! Which of several chords that make one accelerator is the answer.

use std::fmt;

use cabbie_config::{InputCombo, Key};

/// What decided a chord's output.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Source {
    /// An entry of the keymap at this index of `Config::keymaps()`, which
    /// is the order the config loads them in.
    Keymap(usize),
    /// No keymap: the role defaults, or a key passing through unchanged.
    Defaults,
}

/// Where a chord ranks among the chords that make the same output; lower
/// is better. Compared field by field, in declaration order:
///
/// 1. a chord holding Cmd before one without;
/// 2. fewer modifiers before more;
/// 3. a chord on the accelerator's own key, or an app's or a desktop's own
///    keymap, before a keymap for every app and every desktop that makes
///    the key from another key: where Escape reaches the app as Escape,
///    the Escape key outranks the general keymap that turns NumLock into
///    Escape, while an app's Finder-style keymap (Enter for F2) still
///    outranks the key itself, and so does Ubuntu's Shift-Cmd-Q for
///    GNOME's log-out key (Ctrl-Alt-Delete, which Cmd-Option-Delete also
///    types);
/// 4. by [`Source`]: a keymap entry before the role defaults, an earlier
///    keymap (in config load order) before a later one;
/// 5. by the held roles as bits (Cmd 1, Option 2, Ctrl 4, Shift 8), lower
///    first;
/// 6. by the key's code, lower first.
///
/// Two different chords never compare equal (5 and 6 together name the
/// chord), so the order is total and the answer deterministic.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Rank {
    pub without_cmd: bool,
    pub modifiers: usize,
    /// Another key, made into this one by a keymap for every app and
    /// every desktop (or by the defaults).
    pub general_remap: bool,
    pub source: Source,
    pub roles: u8,
    pub key: Key,
}

/// One physical chord that makes an output chord.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Producer {
    /// The chord pressed.
    pub chord: InputCombo,
    pub rank: Rank,
}

/// Shows the chord as an answer does: [`label`].
impl fmt::Display for Producer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&label(&self.chord))
    }
}

/// `chord` as an answer shows it: in `cabbie test` notation (`Cmd-W`,
/// `Cmd-Shift-Z`), except that the key labelled Print Screen, whose kernel
/// name is `SYSRQ`, is `PRINT`. `cabbie test PRINT` plays KEY_PRINT, which
/// types the same keysym, so the answer still plays to the accelerator.
pub fn label(chord: &InputCombo) -> String {
    if chord.key == Key::SYSRQ {
        InputCombo {
            key: Key::PRINT,
            ..*chord
        }
        .to_string()
    } else {
        chord.to_string()
    }
}
