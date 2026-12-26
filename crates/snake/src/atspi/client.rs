//! `AtspiClient`: per-window cache of the frame and its action nodes, and
//! the menu-open read. Activation by name is in `activate.rs`.
//!
//! Flow: the first `actions` (or `activate`, or `focus_in`) for a window
//! maps it to its frame and walks the frame once (`ensure.rs`, `walk.rs`);
//! later calls only re-read the cached nodes' GetActions, and a focus of a
//! cached window is answered that way too, then walked again
//! (`refocus.rs`). A failed call on a cached
//! node (the window, a tab or the app went away) drops the window's entry,
//! and the call maps and walks again once before giving up.
//!
//! Every call into an app has a deadline (`Timeouts`): an app that does not
//! answer gives `AtspiError::Timeout` for that call only. The connection is
//! kept, the entry is kept, and calls on other windows are not held up
//! (`cache.rs`, Locking).

use std::time::{Duration, Instant};

use zbus::Connection;

use super::actions::{union, ActionSnapshot, ReadTiming};
use super::bus::ZbusTree;
use super::cache::{Cache, Entry, Slot};
use super::deadline::{Budget, Deadline, Timeouts};
use super::focus::revalidate;
use super::map::WindowInfo;
use super::tree::{CallError, NodeRef, Tree};
use super::walk::Limits;
use super::AtspiError;

pub struct AtspiClient<T: Tree = ZbusTree> {
    pub(crate) tree: T,
    pub(crate) limits: Limits,
    pub(crate) timeouts: Timeouts,
    pub(crate) cache: std::sync::Mutex<Cache>,
}

/// A successful activation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Activated {
    pub node: NodeRef,
    /// The index DoAction was called with (read just before).
    pub index: i32,
    pub elapsed: Duration,
}

impl AtspiClient<ZbusTree> {
    /// A client over the accessibility bus that `session` (the daemon's
    /// session connection) points to. Connects on first use.
    pub fn new(session: Connection) -> Self {
        AtspiClient::with_tree(ZbusTree::new(session), Limits::default())
    }
}

impl<T: Tree> AtspiClient<T> {
    pub fn with_tree(tree: T, limits: Limits) -> Self {
        AtspiClient {
            tree,
            limits,
            timeouts: Timeouts::default(),
            cache: std::sync::Mutex::new(Cache::default()),
        }
    }

    /// Replaces the per-call deadlines (default: `Timeouts::default()`).
    pub fn with_timeouts(mut self, timeouts: Timeouts) -> Self {
        self.timeouts = timeouts;
        self
    }

    #[cfg(test)]
    pub(crate) fn tree_for_tests(&self) -> &T {
        &self.tree
    }

    /// The tree with this client's deadlines on every call.
    pub(crate) fn timed(&self) -> Deadline<'_, T> {
        Deadline {
            tree: &self.tree,
            limits: self.timeouts,
            budget: None,
        }
    }

    /// The same, with `total` for all the calls made through it from now
    /// on (one operation: `Timeouts::menu_read`, `Timeouts::walk`).
    pub(crate) fn timed_for(&self, total: Duration, what: &'static str) -> Deadline<'_, T> {
        Deadline {
            budget: Some(Budget::starting_now(total, what)),
            ..self.timed()
        }
    }

    pub(crate) fn slot(&self, win: &WindowInfo) -> Slot {
        self.cache.lock().unwrap().slot((win.pid, win.window_id))
    }

    /// The window's actions now: the menu-open path. Maps and walks on
    /// first use; afterwards one GetActions per cached node (nodes created
    /// since the last walk are not seen until the walk that follows the
    /// next `focus_in`, `rewalk`). The
    /// re-read as a whole has `Timeouts::menu_read` (250 ms), a walk
    /// `Timeouts::walk` (1 s); past either it is `Timeout`.
    pub async fn actions(&self, win: &WindowInfo) -> Result<ActionSnapshot, AtspiError> {
        let slot = self.slot(win);
        let mut slot = slot.lock().await;
        self.actions_locked(&mut slot, win).await
    }

    /// `actions`, with the window's slot locked by the caller.
    pub(crate) async fn actions_locked(
        &self,
        slot: &mut Option<Entry>,
        win: &WindowInfo,
    ) -> Result<ActionSnapshot, AtspiError> {
        for _attempt in 0..2 {
            if let Some(walked) = self.ensure(slot, win).await? {
                return Ok(walked);
            }
            let tree = self.timed_for(self.timeouts.menu_read, "menu-open read");
            let entry = slot.as_mut().expect("ensured");
            let started = Instant::now();
            let mut lists = Vec::with_capacity(entry.nodes.len());
            let mut failed = revalidate(
                &tree,
                &entry.frame,
                &entry.nodes,
                &entry.ancestors,
                &mut entry.focus,
            )
            .await
            .err();
            for info in entry.nodes.iter().take_while(|_| failed.is_none()) {
                match tree.actions(&info.node).await {
                    Ok(list) => lists.push(list),
                    Err(e) => {
                        failed = Some(e);
                        break;
                    }
                }
            }
            let read = ReadTiming {
                nodes_read: lists.len() + usize::from(failed.is_some()),
                elapsed: started.elapsed(),
            };
            match failed {
                // A slow app: the refs are fine, the source is missing for
                // this menu (design.md S1-2).
                Some(CallError::Timeout(m)) => return Err(AtspiError::Timeout(m)),
                Some(CallError::Transport(m)) => {
                    *slot = None;
                    return Err(AtspiError::Bus(m));
                }
                Some(e) => {
                    *slot = None;
                    println!("[atspi] cached node failed ({e}); walking again");
                    continue;
                }
                None => {}
            }
            let (actions, skipped) = union(&lists, &entry.focus, &entry.nodes);
            let snap = ActionSnapshot {
                actions,
                nodes: entry.nodes.clone(),
                walk: None,
                read,
                skipped,
                focus: entry.focus.node.clone(),
            };
            println!(
                "[atspi] menu-open read: {} nodes, {} actions in {:.2} ms",
                snap.read.nodes_read,
                snap.actions.len(),
                ms(snap.read.elapsed)
            );
            return Ok(snap);
        }
        Err(AtspiError::WindowChanged)
    }

    /// The window's frame (maps and walks it if not cached).
    pub async fn frame(&self, win: &WindowInfo) -> Result<NodeRef, AtspiError> {
        let slot = self.slot(win);
        let mut slot = slot.lock().await;
        self.ensure(&mut slot, win).await?;
        Ok(slot.as_ref().expect("ensured").frame.clone())
    }

    /// Drops a window's cached refs (call when the window closes, or to
    /// force a new walk).
    pub async fn forget(&self, pid: u32, window_id: u32) {
        self.cache.lock().unwrap().remove((pid, window_id));
    }

    /// Drops every cached window of a process (call when the app exits).
    pub async fn forget_pid(&self, pid: u32) {
        self.cache.lock().unwrap().remove_pid(pid);
    }
}

pub(crate) fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}
