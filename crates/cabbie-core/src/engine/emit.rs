//! Emitting every action form (keys.md, Actions). How the output's
//! modifiers are brought to what each emission needs is in `mods`.

use std::sync::Arc;

use cabbie_config::{
    Action, Builtin, Key, LatchThen, Launcher, Mods, OutputChord, OutputMod, SetValue, StateValue,
    TextValue, us_keystroke,
};

use super::Engine;
use super::held::HeldAs;
use super::mods::ModKeys;
use crate::output::{Effect, KeyValue, OutEvent, Output, Source};

impl Engine {
    /// Taps `key` with exactly `mods` down.
    fn tap(&mut self, mods: ModKeys, key: Key, out: &mut Output) {
        self.set_mods(mods, Source::Synthetic, out);
        // A key already down (passthrough) is lifted so the tap is seen.
        self.lift(key, Source::Synthetic, out);
        self.put(key, KeyValue::Press, Source::Synthetic, out);
        self.put(key, KeyValue::Release, Source::Synthetic, out);
    }

    fn chord(&mut self, chord: OutputChord, out: &mut Output) {
        self.tap(ModKeys::of(chord.mods), chord.key, out);
    }

    /// The chord `action` is, if it is a single chord (a chord, a bind or
    /// a chord launcher): such an action holds its output key while its
    /// input key is held (keys.md, Key repeat).
    pub(crate) fn single_chord(&self, action: &Action) -> Option<OutputChord> {
        match action {
            Action::Chord(c) | Action::Bind(c) => Some(*c),
            Action::Launcher => match self.config.launcher() {
                Launcher::Chord(c) => Some(*c),
                Launcher::Exec(_) => None,
            },
            _ => None,
        }
    }

    /// Presses `chord` for input key `key` (after modmaps) and leaves its
    /// key and modifiers down, returning what the input key is held as; a
    /// bind also holds its modifiers for the held roles.
    pub(crate) fn hold_chord(
        &mut self,
        action: &Action,
        chord: OutputChord,
        key: Key,
        out: &mut Output,
    ) -> HeldAs {
        let mods = ModKeys::of(chord.mods);
        self.set_mods(mods, Source::Synthetic, out);
        self.lift(chord.key, Source::Synthetic, out);
        self.put(chord.key, KeyValue::Press, Source::Synthetic, out);
        if let Action::Bind(_) = action {
            self.bind(mods);
        }
        HeldAs::Chord {
            key,
            out: chord.key,
            mods,
            repeating: false,
        }
    }

    /// Sends `key` out through the role defaults: every held role is
    /// resumed, the modifiers go to rest, and `key` goes down (and stays
    /// down until its input key is released).
    pub(crate) fn defaults(&mut self, key: Key, out: &mut Output) {
        for h in &mut self.held {
            if let HeldAs::Role { resumed, .. } = &mut h.what {
                *resumed = true;
            }
        }
        self.rest(Source::Passthrough, out);
        self.put(key, KeyValue::Press, Source::Passthrough, out);
    }

    /// Types `text` as US-layout keystrokes. A character with none (only
    /// possible for text read from state or a context report) is typed as
    /// `?`.
    fn type_text(&mut self, text: &str, out: &mut Output) {
        let shift = ModKeys::of(Mods::EMPTY.with(OutputMod::Shift));
        for c in text.chars() {
            let stroke = us_keystroke(c)
                .or_else(|| us_keystroke('?'))
                .expect("? is typeable");
            let mods = if stroke.shift { shift } else { ModKeys::EMPTY };
            self.tap(mods, stroke.key, out);
        }
    }

    /// Types `text` through IBus Unicode entry: Ctrl-Shift-U, the code
    /// point in lower-case hex, Space, for each character.
    fn type_unicode(&mut self, text: &str, out: &mut Output) {
        let ctrl_shift = ModKeys::of(Mods::EMPTY.with(OutputMod::Ctrl).with(OutputMod::Shift));
        for c in text.chars() {
            self.tap(ctrl_shift, Key::U, out);
            let mut hex = [0u8; 8];
            let digits = format_hex(c as u32, &mut hex);
            for &d in digits {
                let stroke = us_keystroke(char::from(d)).expect("hex digits are typeable");
                self.tap(ModKeys::EMPTY, stroke.key, out);
            }
            self.tap(ModKeys::EMPTY, Key::SPACE, out);
        }
    }

    fn text_of(&self, v: &TextValue) -> Arc<str> {
        match v {
            TextValue::Literal(s) => s.as_str().into(),
            TextValue::State(id) => match &self.state[id.index()] {
                StateValue::Str(s) => Arc::clone(s),
                StateValue::Bool(b) => b.to_string().into(),
            },
        }
    }

    fn mark_set(&mut self, var: cabbie_config::StateId) {
        if let Some(s) = self.set_this_press.get_mut(var.index()) {
            *s = true;
        }
    }

    /// Runs `action`, a key press's whole action, for input key `key`
    /// (after modmaps). Returns whether `key` went down through the role
    /// defaults (`"pass"`), so that its release lifts it. Leaves the
    /// modifiers where the action left them; the caller puts them back to
    /// rest.
    ///
    /// With IBus not running, an action that would type through it is
    /// skipped ([`Effect::UnicodeSkipped`]) and `key` falls through. That is decided here, once, in the
    /// state the action starts in: a `unicode` element that an earlier
    /// element's `set` selects only midway is skipped like `ignore`, since
    /// a pass inside a sequence would leave `key` down past the chords
    /// after it.
    pub(crate) fn run(&mut self, action: &Action, key: Key, out: &mut Output) -> bool {
        if !self.ibus && self.types_unicode(action) {
            out.push(OutEvent::Effect(Effect::UnicodeSkipped));
            return self.exec(&Action::Pass, key, out);
        }
        self.exec(action, key, out)
    }

    /// Runs `action` or one element of it; see [`Engine::run`].
    fn exec(&mut self, action: &Action, key: Key, out: &mut Output) -> bool {
        match action {
            Action::Chord(c) => self.chord(*c, out),
            Action::Bind(c) => {
                self.chord(*c, out);
                self.bind(ModKeys::of(c.mods));
            }
            Action::Sequence(items) => {
                let mut passed = false;
                for a in items {
                    passed |= self.exec(a, key, out);
                }
                return passed;
            }
            Action::Sleep(d) => {
                self.settle(Source::Synthetic, out);
                out.push(OutEvent::Sleep(*d));
            }
            Action::Text(v) => {
                let text = self.text_of(v);
                self.type_text(&text, out);
            }
            // Selected only midway with IBus not running (see `run`).
            Action::Unicode(_) if !self.ibus => out.push(OutEvent::Effect(Effect::UnicodeSkipped)),
            Action::Unicode(v) => {
                let text = self.text_of(v);
                self.type_unicode(&text, out);
            }
            Action::Ignore => {}
            Action::Pass => {
                self.defaults(key, out);
                return true;
            }
            Action::Set { var, value } => {
                let v = match value {
                    SetValue::Literal(v) => v.clone(),
                    SetValue::State(src) => self.state[src.index()].clone(),
                };
                self.state[var.index()] = v;
                self.mark_set(*var);
            }
            Action::Latch { var, on, off, then } => {
                let was = self.state[var.index()] == StateValue::Bool(true);
                let passed = self.exec(if was { on } else { off }, key, out);
                if *then == LatchThen::Toggle {
                    self.state[var.index()] = StateValue::Bool(!was);
                    self.mark_set(*var);
                }
                return passed;
            }
            Action::Multitap(items) => {
                // A multitap resolves through `pending`, which runs the
                // element for its tap count; here it is one tap.
                return self.exec(&items[0], key, out);
            }
            Action::Launcher => match self.config.launcher().clone() {
                Launcher::Chord(c) => self.chord(c, out),
                Launcher::Exec(argv) => out.push(OutEvent::Effect(Effect::Exec(argv))),
            },
            Action::Exec(argv) => out.push(OutEvent::Effect(Effect::Exec(argv.clone()))),
            Action::Builtin(Builtin::TypeContext) => {
                let report = self.context_report().to_string();
                self.type_text(&report, out);
            }
            Action::Builtin(b) => out.push(OutEvent::Effect(Effect::Builtin(*b))),
            Action::Notify(s) => out.push(OutEvent::Effect(Effect::Notify(s.clone()))),
        }
        false
    }
}

/// Writes `n` in lower-case hex (no leading zeros) into `buf`.
fn format_hex(n: u32, buf: &mut [u8; 8]) -> &[u8] {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut i = buf.len();
    let mut n = n;
    loop {
        i -= 1;
        buf[i] = DIGITS[(n & 0xf) as usize];
        n >>= 4;
        if n == 0 {
            return &buf[i..];
        }
    }
}
