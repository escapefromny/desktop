//! `Gtk3MenuClient`: per-window cache of the menus read from the tree, the
//! menu-open refresh (states only, P0.6: one GetState per item, about 6 ms
//! for Disks' 27 items); clicking an item is in `click.rs`.
//!
//! Flow: `focus_in` (on every FocusChanged) maps the window to its frame
//! (A1's mapping: its own process's app only) and reads its menus; the
//! first `menus` or `click` does the same if nothing is cached. Later
//! `menus` calls only re-read each item's state. A node that is gone or
//! DEFUNCT (GTK3 rebuilt the menu) drops the window's entry and the call
//! reads afresh once, carrying learned popover submenus over (except one
//! that holds the stale node). Items added to a menu without removing any show up
//! from the next `focus_in` on.
//!
//! Locking and deadlines are A1's: each window has its own slot, held for
//! one call on that window; every call into the app has a deadline
//! (`Timeouts`), and a timeout is `AtspiError::Timeout` for that call only
//! (the entry and the connection are kept).

use std::time::{Duration, Instant};

use zbus::Connection;

use super::cache::{carry_learned, find, refresh, unlearn_holding, Entry};
use super::read::{read_menus, ReadStats};
use super::types::{enabled_bits, parse_item_id, state, Gtk3Menu};
use super::{call_error, Gtk3Error, MenuTree};
use crate::atspi::cache::{Cache, Slot};
use crate::atspi::deadline::{Budget, Deadline};
use crate::atspi::ensure::map_window;
use crate::atspi::map::FrameMatch;
use crate::atspi::{AtspiError, CallError, Limits, NodeRef, Timeouts, Tree, WindowInfo, ZbusTree};

pub struct Gtk3MenuClient<T: MenuTree = ZbusTree> {
    pub(super) tree: T,
    limits: Limits,
    pub(super) timeouts: Timeouts,
    cache: std::sync::Mutex<Cache<Entry>>,
}

/// A window's menus now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gtk3Snapshot {
    pub menus: Vec<Gtk3Menu>,
    /// Set when this call read the tree (first use, focus, a stale node).
    pub read: Option<ReadStats>,
    /// GetState calls made by the refresh (0 after a fresh read).
    pub states_read: usize,
    pub elapsed: Duration,
}

impl Gtk3MenuClient<ZbusTree> {
    /// A client over the accessibility bus that `session` points to.
    pub fn new(session: Connection) -> Self {
        Gtk3MenuClient::with_tree(ZbusTree::new(session), Limits::default())
    }
}

impl<T: MenuTree> Gtk3MenuClient<T> {
    pub fn with_tree(tree: T, limits: Limits) -> Self {
        Gtk3MenuClient {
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

    pub(super) fn timed(&self) -> Deadline<'_, T> {
        Deadline {
            tree: &self.tree,
            limits: self.timeouts,
            budget: None,
        }
    }

    /// The same, with `total` for all the calls made through it from now
    /// on (one operation; A1-12).
    pub(super) fn timed_for(&self, total: Duration, what: &'static str) -> Deadline<'_, T> {
        Deadline {
            budget: Some(Budget::starting_now(total, what)),
            ..self.timed()
        }
    }

    pub(super) fn slot(&self, win: &WindowInfo) -> Slot<Entry> {
        self.cache.lock().unwrap().slot((win.pid, win.window_id))
    }

    /// The window got the focus: map it and read its menus again (A1-6),
    /// so menus GTK3 rebuilt or extended since are seen. Popover submenus
    /// learned by a click are carried over when their opener is unchanged.
    pub async fn focus_in(&self, win: &WindowInfo) -> Result<Gtk3Snapshot, Gtk3Error> {
        let started = Instant::now();
        let slot = self.slot(win);
        let mut slot = slot.lock().await;
        let old = slot.take();
        let stats = self.ensure(&mut slot, win).await?.expect("read");
        let entry = slot.as_mut().expect("ensured");
        if let Some(old) = old.filter(|o| o.generation == entry.generation) {
            carry_learned(&old.menus, &mut entry.menus);
        }
        Ok(Gtk3Snapshot {
            menus: entry.menus.clone(),
            read: Some(stats),
            states_read: 0,
            elapsed: started.elapsed(),
        })
    }

    /// The window's menus: the menu-open path. The state refresh as a
    /// whole has `Timeouts::menu_read` (250 ms), a read of the menus
    /// `Timeouts::walk` (1 s); past either it is `Timeout`.
    pub async fn menus(&self, win: &WindowInfo) -> Result<Gtk3Snapshot, Gtk3Error> {
        let started = Instant::now();
        let slot = self.slot(win);
        let mut slot = slot.lock().await;
        // The entry a stale node made us drop: its learned popover
        // submenus are carried into the fresh read, as on focus_in (G1-6).
        let mut stale: Option<Entry> = None;
        for _attempt in 0..2 {
            if let Some(stats) = self.ensure(&mut slot, win).await? {
                let entry = slot.as_mut().expect("ensured");
                if let Some(old) = stale.take().filter(|o| o.generation == entry.generation) {
                    carry_learned(&old.menus, &mut entry.menus);
                }
                return Ok(Gtk3Snapshot {
                    menus: entry.menus.clone(),
                    read: Some(stats),
                    states_read: 0,
                    elapsed: started.elapsed(),
                });
            }
            let tree = self.timed_for(self.timeouts.menu_read, "menu-open refresh");
            let entry = slot.as_mut().expect("ensured");
            let mut count = 0;
            let mut outcome: Result<(), (CallError, NodeRef)> = Ok(());
            for menu in &mut entry.menus {
                outcome = refresh(&tree, &mut menu.items, &mut count).await;
                if outcome.is_err() {
                    break;
                }
            }
            match outcome {
                Ok(()) => {
                    let snap = Gtk3Snapshot {
                        menus: entry.menus.clone(),
                        read: None,
                        states_read: count,
                        elapsed: started.elapsed(),
                    };
                    println!(
                        "[gtk3] menu-open refresh: {count} states in {:.2} ms",
                        snap.elapsed.as_secs_f64() * 1000.0
                    );
                    return Ok(snap);
                }
                // A slow app: the refs are fine, the source is missing for
                // this menu (design.md S1-2).
                Err((CallError::Timeout(m), _)) => return Err(AtspiError::Timeout(m).into()),
                Err((CallError::Transport(m), _)) => {
                    *slot = None;
                    return Err(AtspiError::Bus(m).into());
                }
                Err((e, node)) => {
                    // Not a submenu that holds the stale node itself.
                    let mut old = slot.take().expect("ensured");
                    for menu in &mut old.menus {
                        unlearn_holding(&mut menu.items, &node);
                    }
                    stale = Some(old);
                    println!("[gtk3] cached menu node stale ({e}); reading again");
                }
            }
        }
        Err(AtspiError::WindowChanged.into())
    }

    /// Drops a window's cached menus (window closed, or to force a read).
    pub async fn forget(&self, pid: u32, window_id: u32) {
        self.cache.lock().unwrap().remove((pid, window_id));
    }

    /// Drops every cached window of a process.
    pub async fn forget_pid(&self, pid: u32) {
        self.cache.lock().unwrap().remove_pid(pid);
    }

    /// Maps and reads the window into `slot` unless it holds a valid entry;
    /// returns the read's stats when it read. Called with the slot locked.
    pub(super) async fn ensure(
        &self,
        slot: &mut Option<Entry>,
        win: &WindowInfo,
    ) -> Result<Option<ReadStats>, Gtk3Error> {
        let tree = self.timed();
        tree.ready()
            .await
            .map_err(|e| call_error("connecting", e))?;
        if slot.as_ref().is_some_and(|e| e.valid(tree.generation())) {
            return Ok(None);
        }
        *slot = None;
        // Mapping and reading together: `Timeouts::walk` (A1-12).
        let tree = self.timed_for(self.timeouts.walk, "map and read");
        let FrameMatch { frame, exact } = map_window(&tree, &self.cache, win).await?;
        let (menus, stats) = read_menus(&tree, &frame, self.limits)
            .await
            .map_err(|e| call_error(&format!("reading {frame}"), e))?;
        println!(
            "[gtk3] read {frame}{}: {} menus, {} nodes in {:.2} ms{}",
            if exact {
                ""
            } else {
                " (title differs: not cached)"
            },
            menus.len(),
            stats.visited,
            stats.elapsed.as_secs_f64() * 1000.0,
            if stats.truncated { " (truncated)" } else { "" }
        );
        *slot = Some(Entry {
            // The refs belong to the connection the read used.
            generation: tree.generation(),
            exact,
            menus,
        });
        Ok(Some(stats))
    }
}
