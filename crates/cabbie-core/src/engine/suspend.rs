//! Resuming suspended role keys (keys.md, Modifier suspend and Pointer
//! awareness).
//!
//! A role key is suspended when pressed unless its `suspend` timeout is
//! zero or the pointer was active less than `pointer_recency` ago; then
//! its default output goes down at once. Any pointer activity resumes
//! every held role at once and brings the output modifiers back to rest,
//! so a click lands with them down (Cmd-click arrives as Ctrl-click), even
//! after a remap lifted them. A button press or the wheel (not motion)
//! also resolves every tap-and-hold key whose hold is a modifier as its
//! hold, so CapsLock-click is a Ctrl-click while a CapsLock tapped as the
//! mouse moves still types its tap. The suspend timeout itself is in
//! `deadline`.

use cabbie_config::Key;

use super::held::HeldAs;
use super::{DeviceId, Engine};
use crate::output::{Output, Source};

/// What kind of pointer activity [`Engine::pointer_activity`] reports.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PointerActivity {
    /// Motion, a button release, or a touch contact or a touch moving: the
    /// pointer is in use.
    Motion,
    /// A physical button press or the wheel: something is about to be
    /// clicked or scrolled.
    Button,
}

impl Engine {
    /// Reports pointer activity of `kind` on any pointer device. The
    /// caller classifies the event.
    ///
    /// Every held role is resumed and the output modifiers go to rest at
    /// once, and the time is recorded for the recency window. A
    /// [`PointerActivity::Button`] first resolves every tap-and-hold key
    /// whose hold is a modifier as its hold; motion leaves such a key
    /// undecided, since it resolves on release or its timeout (keys.md,
    /// Actions) and a tap made while the mouse moves is still a tap. While
    /// screen focus is off only the time is recorded.
    ///
    /// The recency window applies to modifiers only: a tap-and-hold key
    /// pressed inside it stays undecided, so its tap still types.
    pub fn pointer_activity(&mut self, kind: PointerActivity, out: &mut Output) {
        self.pointer_at = Some(self.now());
        if !self.screen_focus {
            return;
        }
        if kind == PointerActivity::Button {
            self.resolve_modifier_holds(out);
        }
        for h in &mut self.held {
            if let HeldAs::Role { resumed, .. } = &mut h.what {
                *resumed = true;
            }
        }
        self.rest(Source::Passthrough, out);
    }

    /// Resumes role key `key` on `device` at once if it is still
    /// suspended and its suspend timeout is zero or the pointer was active
    /// within the recency window.
    pub(crate) fn resume_if_instant(&mut self, device: DeviceId, key: Key, out: &mut Output) {
        let Some(i) = self.find_held(device, key) else {
            return;
        };
        let HeldAs::Role {
            used: false,
            resumed: false,
            ..
        } = self.held[i].what
        else {
            return;
        };
        let t = self.timeouts_for(device);
        let now = self.now();
        let recent = self
            .pointer_at
            .is_some_and(|at| now.saturating_duration_since(at) < t.pointer_recency);
        if !t.suspend.is_zero() && !recent {
            return;
        }
        if let HeldAs::Role { resumed, .. } = &mut self.held[i].what {
            *resumed = true;
        }
        self.rest(Source::Passthrough, out);
    }
}
