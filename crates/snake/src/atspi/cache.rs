//! The per-window cache: frame, kept nodes and who listed what last time.
//!
//! Locking: the map of windows sits behind a std mutex that is only held
//! for map operations, never across a call into an app. Each window has its
//! own async slot, held for the duration of one client call on that window
//! (map, walk, read or activate), so calls on one window run one at a time,
//! and an app that stops answering holds up only its own windows, each call
//! for at most the `Timeouts` of the calls it makes.
//!
//! The GTK3 menu client (`gtk3/`) keeps its own `Cache` with its own entry
//! type, under the same rules.

use std::collections::HashMap;
use std::sync::Arc;

use indexmap::IndexMap;
use tokio::sync::Mutex;

use super::actions::NodeInfo;
use super::focus::Focus;
use super::tree::NodeRef;

/// Windows kept in the cache; the least recently used is dropped beyond it.
pub const MAX_WINDOWS: usize = 16;

/// One window's cached entry (None until mapped, or after a failure).
pub(crate) type Slot<E = Entry> = Arc<Mutex<Option<E>>>;

pub(crate) struct Cache<E = Entry> {
    /// (pid, window id) → slot, least recently used first.
    windows: IndexMap<(u32, u32), Slot<E>>,
    /// Bus name → pid on the a11y bus (unique names are never reused on a
    /// bus), valid for `pids_generation`.
    pids: HashMap<String, u32>,
    pids_generation: u64,
}

pub(crate) struct Entry {
    /// The tree generation (a11y bus connection) the refs belong to.
    pub generation: u64,
    pub frame: NodeRef,
    /// False when the frame was taken although its Name is not the
    /// window's title (`map::FrameMatch`): such an entry is used for the
    /// call that made it and never reused.
    pub exact: bool,
    pub nodes: Vec<NodeInfo>,
    /// Per kept node, its kept ancestors' indexes, nearest first.
    pub ancestors: Vec<Vec<usize>>,
    /// The captured focus (`focus.rs`).
    pub focus: Focus,
}

impl Entry {
    /// Whether the entry can be reused under `generation`. A newer
    /// generation means a new bus connection, on which no cached ref is
    /// valid.
    pub fn valid(&self, generation: u64) -> bool {
        self.generation == generation && self.exact
    }
}

impl<E> Default for Cache<E> {
    fn default() -> Self {
        Cache {
            windows: IndexMap::new(),
            pids: HashMap::new(),
            pids_generation: 0,
        }
    }
}

impl<E> Cache<E> {
    /// The window's slot, made the most recently used (created if new).
    /// Evicting beyond `MAX_WINDOWS` only drops the map's reference; a call
    /// in flight keeps its slot until it returns.
    pub fn slot(&mut self, key: (u32, u32)) -> Slot<E> {
        let slot = self.windows.shift_remove(&key).unwrap_or_default();
        self.windows.insert(key, slot.clone());
        while self.windows.len() > MAX_WINDOWS {
            self.windows.shift_remove_index(0);
        }
        slot
    }

    pub fn remove(&mut self, key: (u32, u32)) {
        self.windows.shift_remove(&key);
    }

    pub fn remove_pid(&mut self, pid: u32) {
        self.windows.retain(|(p, _), _| *p != pid);
    }

    /// A copy of the pid cache for `generation` (emptied when the
    /// generation changed: names on an old bus mean nothing on a new one).
    pub fn pids(&mut self, generation: u64) -> HashMap<String, u32> {
        if self.pids_generation != generation {
            self.pids.clear();
            self.pids_generation = generation;
        }
        self.pids.clone()
    }

    /// Merges pids learned on the connection of `generation`.
    pub fn learn_pids(&mut self, generation: u64, pids: HashMap<String, u32>) {
        if self.pids_generation != generation {
            self.pids.clear();
            self.pids_generation = generation;
        }
        self.pids.extend(pids);
    }
}
