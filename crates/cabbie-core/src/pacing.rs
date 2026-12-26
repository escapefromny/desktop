//! Throttle pacing (keys.md, Output): turns the engine's output into the
//! steps a uinput writer performs, in order.
//!
//! - A passthrough key event is written at once, with no added delay.
//! - A synthetic key event gets at least [`MIN_GAP`] before and after it,
//!   plus the throttle's `pre_ms` before and `post_ms` after.
//! - `{ sleep_ms = n }` ([`OutEvent::Sleep`]) becomes a wait of `n`.
//! - Effects keep their place in the order.
//!
//! Adjacent waits are merged into one, so two synthetic events in a row
//! are separated by `post + pre + 2 ms`, and a zero wait is never
//! produced. A batch that ends in a synthetic event ends in its post wait;
//! the writer performs it like any other step, so the next batch (even a
//! passthrough one) cannot land inside it.
//!
//! ```
//! use std::time::Duration;
//! use cabbie_config::Key;
//! use cabbie_core::pacing::{self, Step};
//! use cabbie_core::{KeyValue, OutEvent, Source};
//!
//! let events = [
//!     OutEvent::Key { key: Key::ESC, value: KeyValue::Press, source: Source::Passthrough },
//!     OutEvent::Key { key: Key::TAB, value: KeyValue::Press, source: Source::Synthetic },
//! ];
//! let mut steps = Vec::with_capacity(16);
//! pacing::schedule(&events, Default::default(), &mut steps);
//! assert_eq!(steps, [
//!     Step::Key { key: Key::ESC, value: KeyValue::Press },
//!     Step::Wait(Duration::from_millis(9)),  // 1 ms + pre 8 ms
//!     Step::Key { key: Key::TAB, value: KeyValue::Press },
//!     Step::Wait(Duration::from_millis(13)), // 1 ms + post 12 ms
//! ]);
//! ```

use std::time::Duration;

use cabbie_config::{Key, Throttle};

use crate::output::{Effect, KeyValue, OutEvent, Source};

/// The least time before and after every synthetic key event.
pub const MIN_GAP: Duration = Duration::from_millis(1);

/// One thing the output writer does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    /// Sleep this long before the next step.
    Wait(Duration),
    /// Write this key event (and a sync report) to the uinput keyboard.
    Key { key: Key, value: KeyValue },
    /// Carry out this effect.
    Effect(Effect),
}

/// Appends the steps for `events` to `out`, in order, pacing synthetic key
/// events by `throttle` (see the [module docs](self)). `out` is not
/// cleared, and a wait is merged into a wait already at its end. With
/// enough capacity in `out`, passthrough events cost no allocation.
pub fn schedule(events: &[OutEvent], throttle: Throttle, out: &mut Vec<Step>) {
    let before = MIN_GAP + throttle.pre();
    let after = MIN_GAP + throttle.post();
    for event in events {
        match event {
            OutEvent::Key {
                key,
                value,
                source: Source::Passthrough,
            } => out.push(Step::Key {
                key: *key,
                value: *value,
            }),
            OutEvent::Key {
                key,
                value,
                source: Source::Synthetic,
            } => {
                wait(out, before);
                out.push(Step::Key {
                    key: *key,
                    value: *value,
                });
                wait(out, after);
            }
            OutEvent::Sleep(d) => wait(out, *d),
            OutEvent::Effect(e) => out.push(Step::Effect(e.clone())),
        }
    }
}

/// Appends a wait of `d`, merged into a wait already at the end.
fn wait(out: &mut Vec<Step>, d: Duration) {
    if d.is_zero() {
        return;
    }
    match out.last_mut() {
        Some(Step::Wait(w)) => *w = w.saturating_add(d),
        _ => out.push(Step::Wait(d)),
    }
}

#[cfg(test)]
mod tests;
