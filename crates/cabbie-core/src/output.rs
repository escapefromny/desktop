//! What the engine emits: key events for the uinput keyboard, pauses, and
//! effects the daemon carries out. The engine never sleeps, spawns or
//! does I/O; it records, and the caller acts.

use std::time::Duration;

use cabbie_config::{Builtin, Key};

/// A key event's value, as evdev numbers it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum KeyValue {
    Release = 0,
    Press = 1,
    Repeat = 2,
}

impl KeyValue {
    /// The value for an evdev `EV_KEY` value, if it is one of the three.
    pub const fn from_evdev(value: i32) -> Option<KeyValue> {
        match value {
            0 => Some(KeyValue::Release),
            1 => Some(KeyValue::Press),
            2 => Some(KeyValue::Repeat),
            _ => None,
        }
    }
}

/// Why an output key event exists, which decides its pacing (keys.md,
/// Output).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Source {
    /// Input going out through modmaps and role defaults: written at once.
    Passthrough,
    /// Produced by a keymap action (or the launcher): paced by the
    /// throttle.
    Synthetic,
}

/// Something only the daemon can do.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Effect {
    /// `{ exec = [...] }`, or an exec launcher: spawn detached, no shell.
    Exec(Vec<String>),
    /// `{ notify = "…" }`.
    Notify(String),
    /// A builtin the daemon runs. Never [`Builtin::TypeContext`], which the
    /// engine types itself. For [`Builtin::Diagnostics`] and
    /// [`Builtin::LogContext`] the daemon reads
    /// [`crate::Engine::context_report`].
    Builtin(Builtin),
    /// F15 (inventory gap G12): write a diagnostics dump to the log. The
    /// daemon logs [`crate::Engine::context_report`] and the output keys
    /// that are down ([`crate::Engine::output_down`]), with no
    /// notification.
    DiagnosticsDump,
    /// F16, or Left Ctrl + Left Alt + Escape held for 2 s (keys.md,
    /// Lifecycle): the engine has already released every output key
    /// ([`crate::Engine::release_all`]); the daemon must now act as
    /// `SetEnabled(false)`: let go of every grab and stop feeding the
    /// engine until enabled again.
    EmergencyDisable,
    /// A `unicode` action was skipped because IBus is not running
    /// (keys.md, Errors and edge cases); its key fell through. Pushed once
    /// per skipped action, before the fall-through's key events. The daemon
    /// logs and notifies the first one of a session.
    UnicodeSkipped,
}

/// One output event.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OutEvent {
    Key {
        key: Key,
        value: KeyValue,
        source: Source,
    },
    /// `{ sleep_ms = n }` inside a sequence: wait before the next event.
    Sleep(Duration),
    Effect(Effect),
}

/// A buffer the engine appends output to. The caller owns it, drains it
/// after each call, and reuses it, so steady-state passthrough never
/// allocates.
#[derive(Debug, Default)]
pub struct Output {
    events: Vec<OutEvent>,
}

impl Output {
    /// An empty buffer with room for `capacity` events.
    pub fn with_capacity(capacity: usize) -> Self {
        Output {
            events: Vec::with_capacity(capacity),
        }
    }

    /// The events, oldest first.
    pub fn events(&self) -> &[OutEvent] {
        &self.events
    }

    /// Removes and yields every event, keeping the allocation.
    pub fn drain(&mut self) -> impl Iterator<Item = OutEvent> + '_ {
        self.events.drain(..)
    }

    /// Forgets every event, keeping the allocation.
    pub fn clear(&mut self) {
        self.events.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub(crate) fn key(&mut self, key: Key, value: KeyValue, source: Source) {
        self.events.push(OutEvent::Key { key, value, source });
    }

    pub(crate) fn push(&mut self, event: OutEvent) {
        self.events.push(event);
    }
}

/// Which output keys are down. One bit per key code, so it never
/// allocates.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pressed {
    bits: [u64; Pressed::WORDS],
}

impl Pressed {
    /// Key codes below 0x300 cover every `KEY_*` name.
    const WORDS: usize = 12;

    fn slot(key: Key) -> (usize, u64) {
        let code = key.code() as usize;
        debug_assert!(code < Self::WORDS * 64, "key code {code} out of range");
        ((code / 64).min(Self::WORDS - 1), 1 << (code % 64))
    }

    pub(crate) fn is_down(&self, key: Key) -> bool {
        let (w, b) = Self::slot(key);
        self.bits[w] & b != 0
    }

    pub(crate) fn set(&mut self, key: Key, down: bool) {
        let (w, b) = Self::slot(key);
        if down {
            self.bits[w] |= b;
        } else {
            self.bits[w] &= !b;
        }
    }

    /// Every key that is down, in code order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = Key> + '_ {
        Key::all().filter(|&k| self.is_down(k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evdev_values() {
        assert_eq!(KeyValue::from_evdev(0), Some(KeyValue::Release));
        assert_eq!(KeyValue::from_evdev(1), Some(KeyValue::Press));
        assert_eq!(KeyValue::from_evdev(2), Some(KeyValue::Repeat));
        assert_eq!(KeyValue::from_evdev(3), None);
        assert_eq!(KeyValue::from_evdev(-1), None);
        assert_eq!(KeyValue::Repeat as i32, 2);
    }

    #[test]
    fn pressed_tracks_every_named_key() {
        let mut p = Pressed::default();
        for k in Key::all() {
            assert!(!p.is_down(k));
            p.set(k, true);
            assert!(p.is_down(k), "{k:?}");
        }
        assert_eq!(p.iter().count(), Key::all().count());
        for k in Key::all() {
            p.set(k, false);
        }
        assert_eq!(p.iter().count(), 0);
    }

    #[test]
    fn output_buffer_keeps_its_allocation() {
        let mut out = Output::with_capacity(8);
        out.key(Key::ESC, KeyValue::Press, Source::Passthrough);
        out.push(OutEvent::Sleep(Duration::from_millis(5)));
        assert_eq!(out.len(), 2);
        let drained: Vec<_> = out.drain().collect();
        assert_eq!(drained.len(), 2);
        assert!(out.is_empty());
        assert!(out.events.capacity() >= 8);
        out.key(Key::ESC, KeyValue::Release, Source::Synthetic);
        out.clear();
        assert!(out.events().is_empty());
    }
}
