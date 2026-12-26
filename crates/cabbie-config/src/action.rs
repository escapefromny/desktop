//! Keymap actions (keys.md, Actions).

mod show;

pub use show::Show;

use std::time::Duration;

use crate::chord::OutputChord;
use crate::state::{StateId, StateValue};

named_enum! {
    /// A built-in command.
    pub enum Builtin {
        ToggleEnabled = "toggle_enabled",
        ToggleForcedNumpad = "toggle_forced_numpad",
        ToggleCapslockNotify = "toggle_capslock_notify",
        ToggleNumlockNotify = "toggle_numlock_notify",
        Diagnostics = "diagnostics",
        /// Type the context report that `diagnostics` shows (inventory gap
        /// G7).
        TypeContext = "type_context",
        /// Write the context report to the log as one line, emitting
        /// nothing (inventory gap G8).
        LogContext = "log_context",
    }
}

named_enum! {
    /// What a latch does to its variable after acting.
    pub enum LatchThen {
        /// Flip the variable.
        Toggle = "toggle",
        /// Leave the variable as it is.
        Keep = "keep",
    }
}

/// Text to type: written in the config, or read from a string state
/// variable when the action fires (`"$name"`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TextValue {
    Literal(String),
    State(StateId),
}

/// The value a `set` action stores: written in the config, or copied from
/// another variable of the same kind (`"$name"`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SetValue {
    Literal(StateValue),
    State(StateId),
}

/// The right-hand side of a keymap entry.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Action {
    /// `"Ctrl-Shift-T"`: emit a chord.
    Chord(OutputChord),
    /// `[a, b, …]`: each action in turn. Never empty.
    Sequence(Vec<Action>),
    /// `{ bind = "Alt-Tab" }`: a chord whose modifiers stay held while the
    /// input role is held. Always has at least one modifier.
    Bind(OutputChord),
    /// `{ sleep_ms = n }`, 0–2000, only inside a sequence.
    Sleep(Duration),
    /// `{ text = "…" }`: type as US-layout keystrokes. A literal is never
    /// empty and every character is typeable ([`crate::text::us_keystroke`]).
    Text(TextValue),
    /// `{ unicode = "…" }`: type through IBus Unicode entry. A literal is
    /// never empty and has no control characters.
    Unicode(TextValue),
    /// `"ignore"`: swallow the combo.
    Ignore,
    /// `"pass"`: emit the input through the role defaults, stopping lower
    /// keymaps from matching.
    Pass,
    /// `{ set = "name", value = … }`.
    Set { var: StateId, value: SetValue },
    /// `{ latch = "name", on = a, off = b, then = "toggle" | "keep" }`: act
    /// as `on` if the boolean variable is true, else as `off`.
    Latch {
        var: StateId,
        on: Box<Action>,
        off: Box<Action>,
        then: LatchThen,
    },
    /// `{ multitap = [a1, a2, …] }`: act by tap count within `tap_interval`.
    /// At least two actions; only as a whole entry.
    Multitap(Vec<Action>),
    /// `"launcher"`: the configured launcher.
    Launcher,
    /// `{ exec = ["cmd", "arg"] }`: spawn detached, with no shell. The
    /// program is never empty.
    Exec(Vec<String>),
    /// `{ builtin = "…" }`.
    Builtin(Builtin),
    /// `{ notify = "…" }`: show a desktop notification (inventory gap G6).
    /// Never empty, and has no control characters other than newlines.
    Notify(String),
}
