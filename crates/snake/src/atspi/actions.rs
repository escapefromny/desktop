//! The union of the cached nodes' action lists, and what a caller may read
//! from it.
//!
//! Presence means enabled (plan F2): GTK lists an action on a node only
//! while it is enabled (and has no parameter). One exception, from P0.6:
//! GTK leaves `clipboard.cut` and `clipboard.copy` listed with no selection,
//! so for those presence says nothing; see `presence_means_enabled`.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use super::focus::{candidates, Focus};
use super::tree::NodeRef;
use super::walk::{is_gaction_name, WalkStats};

/// Where an action can be run right now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionLoc {
    /// Index into `ActionSnapshot::nodes` of the node that runs it: the
    /// focused node or its nearest ancestor that lists it; for an action
    /// that is not widget-scoped (`focus.rs`), failing those, the first
    /// other node in walk order (breadth first, the frame first).
    pub node: usize,
    /// Its position in that node's list at read time. Lists are live and
    /// indexes shift, so `AtspiClient::activate` reads the list again
    /// instead of trusting this.
    pub index: i32,
    /// Other nodes that list the same name and may run it, in the order
    /// `activate` would try them. A widget-scoped action listed by a node
    /// off the focus chain (a sibling label) is not here, and an action
    /// only such nodes list is not in the snapshot at all.
    pub also_on: Vec<usize>,
}

/// A cached node, for callers that want provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeInfo {
    pub node: NodeRef,
    /// Depth below the frame (0 = the frame).
    pub depth: usize,
}

/// The cost of one menu-open read (P0.6 measured 1 to 2 ms per GetActions).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadTiming {
    /// GetActions calls made.
    pub nodes_read: usize,
    pub elapsed: Duration,
}

/// The actions available in a window at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActionSnapshot {
    /// Action name → where it runs. Only GAction-style names (`group.name`).
    pub actions: BTreeMap<String, ActionLoc>,
    pub nodes: Vec<NodeInfo>,
    /// Set when this call had to map the window and walk its tree (first
    /// use, or after the cache was invalidated); the lists were read during
    /// the walk, so `read` is then empty.
    pub walk: Option<WalkStats>,
    pub read: ReadTiming,
    /// Names seen that are not GAction-style (`click`, ...), skipped.
    pub skipped: usize,
    /// The focused node the snapshot was resolved for (`focus.rs`): the
    /// node last seen FOCUSED while the window was active, if any.
    pub focus: Option<NodeRef>,
}

impl ActionSnapshot {
    /// Present in the list now. See `presence_means_enabled` before
    /// treating this as "enabled".
    pub fn has(&self, name: &str) -> bool {
        self.actions.contains_key(name)
    }
}

/// False for actions whose presence in a list does not track their enabled
/// state: `clipboard.cut` and `clipboard.copy` (P0.6: listed without a
/// selection; GTK updates them lazily). Callers keep a keystroke source
/// first for those.
pub fn presence_means_enabled(name: &str) -> bool {
    !matches!(name, "clipboard.cut" | "clipboard.copy")
}

/// The union of per-node lists, given in walk order (`lists[i]` is
/// `nodes[i]`'s). Each name maps to the first of `focus::candidates` that
/// lists it, at its index in that node's full list.
pub(crate) fn union(
    lists: &[Vec<String>],
    focus: &Focus,
    nodes: &[NodeInfo],
) -> (BTreeMap<String, ActionLoc>, usize) {
    let mut names: BTreeSet<&str> = BTreeSet::new();
    let mut skipped = 0;
    for list in lists {
        for name in list {
            if is_gaction_name(name) {
                names.insert(name);
            } else {
                skipped += 1;
            }
        }
    }
    let mut out = BTreeMap::new();
    for name in names {
        let mut listing = candidates(name, focus, nodes)
            .into_iter()
            .filter(|i| lists.get(*i).is_some_and(|l| l.iter().any(|n| n == name)));
        let Some(node) = listing.next() else {
            continue;
        };
        out.insert(
            name.to_string(),
            ActionLoc {
                node,
                index: index_of(&lists[node], name).expect("listed"),
                also_on: listing.collect(),
            },
        );
    }
    (out, skipped)
}

/// The current index of `name` in `list`, if listed.
pub(crate) fn index_of(list: &[String], name: &str) -> Option<i32> {
    list.iter().position(|n| n == name).map(|i| i as i32)
}
