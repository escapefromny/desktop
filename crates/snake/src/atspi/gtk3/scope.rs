//! The walk rules every G1 read follows (A1-4): each node is visited once
//! (a child that links back up, or a node listed under two parents, is not
//! read again), and a child on another bus name than the frame's (another
//! application's object) is never followed: clicking it would run
//! something in another process.

use std::collections::HashSet;

use crate::atspi::{CallError, NodeRef};

pub(crate) struct Scope {
    bus: String,
    seen: HashSet<NodeRef>,
}

impl Scope {
    /// A read starting at `root` (the frame, or a popover page), which
    /// counts as seen.
    pub fn new(root: &NodeRef) -> Self {
        Scope {
            bus: root.bus_name.clone(),
            seen: HashSet::from([root.clone()]),
        }
    }

    /// Whether `node` belongs to the frame's application.
    pub fn owns(&self, node: &NodeRef) -> bool {
        node.bus_name == self.bus
    }

    /// The children worth visiting, in order: the app's own, not seen yet.
    /// They count as seen from now on.
    pub fn admit(&mut self, kids: Vec<NodeRef>) -> Vec<NodeRef> {
        kids.into_iter()
            .filter(|k| k.bus_name == self.bus && self.seen.insert(k.clone()))
            .collect()
    }
}

/// An error that ends a whole read rather than skipping one node or menu:
/// the bus is gone, or the app stopped answering (every further call would
/// wait its deadline too).
pub(crate) fn fatal(e: &CallError) -> bool {
    matches!(e, CallError::Transport(_) | CallError::Timeout(_))
}

/// `r`, with a non-fatal error read as `T::default()` (an optional
/// property such as a title fallback).
pub(crate) fn soft<T: Default>(r: Result<T, CallError>) -> Result<T, CallError> {
    match r {
        Err(e) if fatal(&e) => Err(e),
        r => Ok(r.unwrap_or_default()),
    }
}
