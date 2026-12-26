//! The launcher, screen focus and notification settings.

use crate::chord::{Mods, OutputChord, OutputMod};
use crate::keys::Key;

/// What the `"launcher"` action does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Launcher {
    /// Emit a chord.
    Chord(OutputChord),
    /// Spawn a program, detached, with no shell.
    Exec(Vec<String>),
}

impl Default for Launcher {
    /// `Shift-Ctrl-Space`, which the install binds to GNOME's overview.
    fn default() -> Self {
        Launcher::Chord(OutputChord {
            mods: Mods::EMPTY.with(OutputMod::Shift).with(OutputMod::Ctrl),
            key: Key::SPACE,
        })
    }
}

/// `[screen_focus]` (keys.md, Screen focus).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ScreenFocus {
    /// Whether the KVM log watcher runs.
    pub watch: bool,
}

impl Default for ScreenFocus {
    fn default() -> Self {
        ScreenFocus { watch: true }
    }
}

/// `[notifications]`: which events are reported through
/// `org.freedesktop.Notifications`. All default to on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Notifications {
    pub capslock: bool,
    pub numlock: bool,
    pub forced_numpad: bool,
    pub config_errors: bool,
}

impl Default for Notifications {
    fn default() -> Self {
        Notifications {
            capslock: true,
            numlock: true,
            forced_numpad: true,
            config_errors: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults() {
        let Launcher::Chord(chord) = Launcher::default() else {
            panic!("default launcher is a chord");
        };
        assert_eq!(chord, "Shift-Ctrl-Space".parse().unwrap());
        assert!(ScreenFocus::default().watch);
        let n = Notifications::default();
        assert!(n.capslock && n.numlock && n.forced_numpad && n.config_errors);
    }
}
