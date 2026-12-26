//! Screen-focus state shared by the watcher and `SetScreenFocus` callers.
//!
//! Every writer calls [`ScreenFocus::set`]; the most recent write wins.
//! Each change of value is sent, in write order, to the receiver returned by
//! [`ScreenFocus::new`], which the engine drains to switch remapping on or
//! off. When the watcher stops following a log (process exit, failure,
//! shutdown, panic) it calls [`ScreenFocus::restore`], which turns focus
//! back on only if the watcher's own write is the one that turned it off,
//! so a broken watcher never leaves the keyboard unmapped and never
//! overrides a later `SetScreenFocus(false)`.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Who wrote a screen-focus value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FocusSource {
    /// The built-in KVM log watcher.
    Watcher,
    /// Anything else, such as a D-Bus `SetScreenFocus` call.
    External,
}

/// A change of screen focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusChange {
    pub has_focus: bool,
    pub source: FocusSource,
}

#[derive(Debug)]
struct State {
    has_focus: bool,
    last_writer: Option<FocusSource>,
    changes: Sender<FocusChange>,
}

/// A cloneable handle to the screen-focus state. It starts focused.
#[derive(Clone, Debug)]
pub struct ScreenFocus {
    state: Arc<Mutex<State>>,
}

impl ScreenFocus {
    /// A focused state and the receiver of its changes.
    pub fn new() -> (ScreenFocus, Receiver<FocusChange>) {
        let (changes, rx) = mpsc::channel();
        let state = State {
            has_focus: true,
            last_writer: None,
            changes,
        };
        (
            ScreenFocus {
                state: Arc::new(Mutex::new(state)),
            },
            rx,
        )
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether this machine's screen has input focus.
    pub fn has_focus(&self) -> bool {
        self.lock().has_focus
    }

    /// Writes a value; the latest write wins. Returns whether it changed
    /// the value, in which case the change is sent to the receiver.
    pub fn set(&self, has_focus: bool, source: FocusSource) -> bool {
        let mut state = self.lock();
        state.last_writer = Some(source);
        if state.has_focus == has_focus {
            return false;
        }
        state.has_focus = has_focus;
        // A dropped receiver means nobody is listening any more.
        let _ = state.changes.send(FocusChange { has_focus, source });
        true
    }

    /// Turns focus back on if it is off because of `source`'s last write.
    /// Returns whether it changed the value.
    pub fn restore(&self, source: FocusSource) -> bool {
        let mut state = self.lock();
        if state.has_focus || state.last_writer != Some(source) {
            return false;
        }
        state.has_focus = true;
        let _ = state.changes.send(FocusChange {
            has_focus: true,
            source,
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use FocusSource::{External, Watcher};

    fn drain(rx: &Receiver<FocusChange>) -> Vec<(bool, FocusSource)> {
        rx.try_iter().map(|c| (c.has_focus, c.source)).collect()
    }

    #[test]
    fn starts_focused_with_no_changes() {
        let (focus, rx) = ScreenFocus::new();
        assert!(focus.has_focus());
        assert!(drain(&rx).is_empty());
    }

    #[test]
    fn latest_write_wins_across_sources() {
        let (focus, rx) = ScreenFocus::new();
        assert!(focus.set(false, Watcher));
        assert!(focus.set(true, External));
        assert!(focus.set(false, External));
        assert!(focus.set(true, Watcher));
        assert!(focus.has_focus());
        assert_eq!(
            drain(&rx),
            [
                (false, Watcher),
                (true, External),
                (false, External),
                (true, Watcher)
            ]
        );
    }

    #[test]
    fn rewriting_the_same_value_sends_nothing() {
        let (focus, rx) = ScreenFocus::new();
        assert!(!focus.set(true, External));
        assert!(focus.set(false, Watcher));
        assert!(!focus.set(false, Watcher));
        assert_eq!(drain(&rx), [(false, Watcher)]);
    }

    #[test]
    fn restore_undoes_the_watchers_own_off() {
        let (focus, rx) = ScreenFocus::new();
        focus.set(false, Watcher);
        assert!(focus.restore(Watcher));
        assert!(focus.has_focus());
        assert_eq!(drain(&rx), [(false, Watcher), (true, Watcher)]);
        assert!(!focus.restore(Watcher));
    }

    #[test]
    fn restore_never_overrides_a_later_external_off() {
        let (focus, rx) = ScreenFocus::new();
        focus.set(false, Watcher);
        focus.set(false, External);
        assert!(!focus.restore(Watcher));
        assert!(!focus.has_focus());
        assert_eq!(drain(&rx), [(false, Watcher)]);
    }

    #[test]
    fn restore_is_a_no_op_when_focused_or_never_written() {
        let (focus, rx) = ScreenFocus::new();
        assert!(!focus.restore(Watcher));
        focus.set(false, External);
        focus.set(true, Watcher);
        assert!(!focus.restore(Watcher));
        assert!(!focus.restore(External));
        assert_eq!(drain(&rx), [(false, External), (true, Watcher)]);
    }

    #[test]
    fn clones_share_one_state() {
        let (focus, rx) = ScreenFocus::new();
        let other = focus.clone();
        other.set(false, External);
        assert!(!focus.has_focus());
        assert_eq!(drain(&rx), [(false, External)]);
    }

    #[test]
    fn writes_survive_a_dropped_receiver() {
        let (focus, rx) = ScreenFocus::new();
        drop(rx);
        assert!(focus.set(false, External));
        assert!(!focus.has_focus());
    }

    #[test]
    fn writes_survive_a_poisoned_lock() {
        let (focus, _rx) = ScreenFocus::new();
        let other = focus.clone();
        let _ = std::thread::spawn(move || {
            let _guard = other.state.lock().unwrap();
            panic!("poison the lock");
        })
        .join();
        assert!(focus.set(false, Watcher));
        assert!(focus.restore(Watcher));
    }
}
