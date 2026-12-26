//! Why the engine did what it did, recorded when tracing is on
//! ([`crate::Engine::set_trace`]) for `cabbie test` and diagnostics.

use cabbie_config::{InputCombo, Key, ModTarget};

/// One decision, in the order the engine made them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Modmap number `modmap` (in [`cabbie_config::Config::modmaps`]) took
    /// physical `key`. `target` is what it made of the key: for a
    /// multipurpose modmap, the tap key ([`ModTarget::Key`]) or the hold
    /// target, once it resolves.
    Modmap {
        modmap: usize,
        key: Key,
        target: ModTarget,
    },
    /// Keymap number `keymap` (in [`cabbie_config::Config::keymaps`]) had
    /// the entry `combo` (as written in the config) for the held keys.
    Keymap { keymap: usize, combo: InputCombo },
    /// No keymap had an entry for `combo` (the held keys in Mac terms), so
    /// it went out through the role defaults.
    Defaults { combo: InputCombo },
    /// A multitap entry of keymap `keymap` resolved after `taps` taps.
    Multitap {
        keymap: usize,
        combo: InputCombo,
        taps: usize,
    },
}
