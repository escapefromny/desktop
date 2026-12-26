//! A window getting the focus (B1-13, R4-2): `focus_in` answers from the
//! window's cached walk when it has one, and `rewalk` walks it again
//! afterwards, off the answer, to find nodes created since (a new tab, a
//! search bar built on demand, the text view of a new document: the
//! reason the walk exists).
//!
//! - A window's first focus walks it, as before.
//! - A cached window is answered by the menu-open read (`actions`: the
//!   focus check, then GetActions per cached node, `Timeouts::menu_read`),
//!   about 17 ms for Files where its walk takes about 200 ms. When that
//!   read fails (a cached node went away and the walk after it failed too,
//!   a slow app, a broken connection), the entry is dropped and the window
//!   walked, as before.
//! - A1-10's wait for the window to be active applies to whichever read
//!   answers the focus.
//! - `rewalk` walks without holding the window's slot: menu-open reads
//!   and activations meanwhile run on the cached entry and never see a
//!   half-built one. The new entry replaces it when the walk is done. If
//!   the walk saw the window inactive (snake's own menu or a shell surface
//!   took the keyboard), the focus captured before stands, looked up among
//!   the new nodes, as for any read while the window is inactive
//!   (`focus.rs`).

use std::time::Instant;

use super::actions::ActionSnapshot;
use super::client::{ms, AtspiClient};
use super::ensure::{call_err, Walked};
use super::focus::{wait_active, Focus};
use super::map::WindowInfo;
use super::tree::{NodeRef, Tree};
use super::AtspiError;

impl<T: Tree> AtspiClient<T> {
    /// The window got the focus: its actions, from the cached nodes when
    /// the window has an entry (`walk` is then None in the snapshot, and
    /// the caller should `rewalk` it), else from a walk. The integrator
    /// calls this on every FocusChanged for a window snake may serve. If
    /// the read saw the window inactive or nothing focused (the shell's
    /// focus change can arrive before GTK has the keyboard), it then waits
    /// up to `Timeouts::focus_wait` (1 s) for the window to be active and
    /// captures the focus then (`await_focus`), without holding up other
    /// calls on the window; the integrator should not hold up other events
    /// on it either.
    pub async fn focus_in(&self, win: &WindowInfo) -> Result<ActionSnapshot, AtspiError> {
        let slot = self.slot(win);
        let (snap, frame) = {
            let mut slot = slot.lock().await;
            let cached = match slot.is_some() {
                true => self.actions_locked(&mut slot, win).await.inspect_err(|e| {
                    println!("[atspi] focus_in: the cached read failed ({e}); walking again");
                }),
                false => Err(AtspiError::WindowChanged),
            };
            let snap = match cached {
                Ok(snap) => snap,
                Err(_) => {
                    *slot = None;
                    self.ensure(&mut slot, win).await?.expect("walked")
                }
            };
            let entry = slot.as_ref().expect("read or walked");
            if entry.focus.active && entry.focus.node.is_some() {
                return Ok(snap);
            }
            (snap, entry.frame.clone())
        };
        self.await_focus(win, snap, &frame).await
    }

    /// Review A1-10: `focus_in` runs on the shell's focus change, which can
    /// reach snake before GTK has the keyboard (picking a window in the
    /// overview: about 0.5 s under the headless shell, until the overview
    /// has closed). The read then sees the window inactive and nothing
    /// FOCUSED, and that capture would stand for the whole focus (the
    /// menu-open reads happen while snake's menu holds the keyboard), so
    /// widget actions would never be offered. So wait up to
    /// `Timeouts::focus_wait` for the window to be active, then read again
    /// (`actions`: the focus check, then the lists). The window's slot is
    /// not held while waiting: a menu-open read or an activation meanwhile
    /// runs at once, on the earlier capture. A window that stays inactive,
    /// or a read that fails, leaves the first read's snapshot.
    async fn await_focus(
        &self,
        win: &WindowInfo,
        first: ActionSnapshot,
        frame: &NodeRef,
    ) -> Result<ActionSnapshot, AtspiError> {
        let started = Instant::now();
        let active = wait_active(&self.timed(), frame, self.timeouts.focus_wait).await;
        let outcome = match active {
            Ok(true) => self.actions(win).await,
            Ok(false) => Err(AtspiError::Call("the window did not become active".into())),
            Err(e) => Err(call_err("waiting for the window", e)),
        };
        println!(
            "[atspi] focus_in waited {:.2} ms for {frame}: {}",
            ms(started.elapsed()),
            match &outcome {
                Ok(s) => format!("focus {:?}", s.focus.as_ref().map(|n| n.to_string())),
                Err(e) => format!("{e}; keeping the first read's capture"),
            }
        );
        match outcome {
            Ok(fresh) => Ok(ActionSnapshot {
                walk: first.walk,
                ..fresh
            }),
            Err(_) => Ok(first),
        }
    }

    /// Walks the window again and replaces its cache entry with the walk
    /// (see the module doc). The snapshot of the new entry.
    pub async fn rewalk(&self, win: &WindowInfo) -> Result<ActionSnapshot, AtspiError> {
        // Taken first: if the window is forgotten meanwhile (closed), the
        // walk goes to the dropped slot, not back into the cache.
        let slot = self.slot(win);
        let mut walked = self.walk_window(win).await?;
        let mut slot = slot.lock().await;
        if !walked.entry.focus.active {
            if let Some(old) = slot
                .as_ref()
                .filter(|o| o.generation == walked.entry.generation)
            {
                walked.entry.focus = carried(&old.focus, &walked);
            }
        }
        let snap = walked.snapshot();
        println!(
            "[atspi] background walk of {}: {} nodes kept, {} actions, focus {}",
            walked.entry.frame,
            walked.entry.nodes.len(),
            snap.actions.len(),
            snap.focus
                .as_ref()
                .map_or("unknown".into(), |n| n.to_string())
        );
        *slot = Some(walked.entry);
        Ok(snap)
    }
}

/// The focus `old`, captured while the window was active, in a walk that
/// saw the window inactive: the same node, with its chain in the new walk,
/// when the walk kept it; else none known.
fn carried(old: &Focus, walked: &Walked) -> Focus {
    let found = old.node.as_ref().and_then(|node| {
        Some((
            node,
            walked.entry.nodes.iter().position(|n| n.node == *node)?,
        ))
    });
    match found {
        Some((node, i)) => {
            let mut chain = vec![i];
            chain.extend(&walked.entry.ancestors[i]);
            Focus {
                node: Some(node.clone()),
                chain,
                active: false,
            }
        }
        None => Focus::default(),
    }
}
