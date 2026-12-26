//! One bounded walk under a frame, collecting the nodes that implement
//! Action and list GAction-style names (`group.name`). The frame's list is
//! not everything: widget-class actions installed on a child appear on that
//! child, and Edit actions (`clipboard.*`, `text.*`) on the text widget
//! (design.md, "Where actions live").

use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

use super::focus::Focus;
use super::tree::{CallError, NodeRef, Tree, IFACE_ACTION, STATE_ACTIVE, STATE_FOCUSED};

/// Bounds on the walk. P0.6: Text Editor's whole tree is 85 nodes, Disks 99.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Levels below the frame (the frame is depth 0).
    pub max_depth: usize,
    /// Nodes visited, the frame included.
    pub max_nodes: usize,
    /// Nodes kept (each costs one GetActions per menu open).
    pub max_action_nodes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_depth: 24,
            max_nodes: 600,
            max_action_nodes: 48,
        }
    }
}

/// A node kept by the walk, with the action list read during the walk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    pub node: NodeRef,
    pub depth: usize,
    pub actions: Vec<String>,
    /// Indexes (into the kept list) of the kept ancestors, nearest first.
    pub ancestors: Vec<usize>,
}

/// What one walk found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Walked {
    pub found: Vec<Found>,
    pub stats: WalkStats,
    /// The node GTK reports FOCUSED (only while its window is active), and
    /// its chain of kept nodes; empty if none is.
    pub focus: Focus,
}

/// What a walk cost and found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WalkStats {
    pub elapsed: Duration,
    /// Nodes visited (GetInterfaces + GetChildren + GetState each).
    pub visited: usize,
    /// Nodes kept for later re-reads.
    pub action_nodes: usize,
    /// True when a limit stopped the walk early.
    pub truncated: bool,
}

/// A GAction-style name: `group.action`, as GTK4 lists window, app and
/// widget-class actions. Widget activations such as GTK's `click` or
/// `activate` have no group and are not menu actions.
pub(crate) fn is_gaction_name(name: &str) -> bool {
    match name.split_once('.') {
        Some((group, action)) => {
            !group.is_empty() && !action.is_empty() && !name.chars().any(char::is_whitespace)
        }
        None => false,
    }
}

/// Walks breadth first from `frame`. The frame is kept whenever it has the
/// Action interface, even with no names listed yet, so actions it enables
/// later are seen; a descendant is kept only if it lists at least one
/// GAction name now. Errors on a descendant skip it (it may be going away);
/// an error on the frame fails the walk, and so does a timeout anywhere.
///
/// Each node is visited once (a child that links back up, or a node listed
/// under two parents, is not walked again), and a child on another bus
/// name than the frame's (another application's object) is never
/// followed: its actions would run in another process.
///
/// The walk also reads every node's state, to capture the focused widget
/// (`Focus`): the deepest node reported FOCUSED, with the kept nodes that
/// are it or its ancestors. GTK4 reports FOCUSED only while the window is
/// active, which it is when `AtspiClient::focus_in` walks.
pub(crate) async fn walk<T: Tree>(
    tree: &T,
    frame: &NodeRef,
    limits: Limits,
) -> Result<Walked, CallError> {
    let started = Instant::now();
    let mut stats = WalkStats::default();
    let mut kept: Vec<Found> = Vec::new();
    let mut focus = Focus::default();
    let mut focus_depth = 0;
    let mut frame_active = false;
    // (node, depth, its kept ancestors nearest first)
    let mut queue = VecDeque::from([(frame.clone(), 0usize, Vec::<usize>::new())]);
    let mut seen: HashSet<NodeRef> = HashSet::from([frame.clone()]);
    while let Some((node, depth, ancestors)) = queue.pop_front() {
        if stats.visited >= limits.max_nodes {
            stats.truncated = true;
            break;
        }
        stats.visited += 1;
        let is_frame = depth == 0;
        match visit(tree, &node).await {
            Ok((actions, children, state)) => {
                let mut chain = ancestors.clone();
                if let Some(actions) = actions {
                    if is_frame || actions.iter().any(|a| is_gaction_name(a)) {
                        if kept.len() >= limits.max_action_nodes {
                            stats.truncated = true;
                        } else {
                            chain.insert(0, kept.len());
                            kept.push(Found {
                                node: node.clone(),
                                depth,
                                actions,
                                ancestors: ancestors.clone(),
                            });
                        }
                    }
                }
                if is_frame {
                    frame_active = state & STATE_ACTIVE != 0;
                }
                if state & STATE_FOCUSED != 0 && (focus.node.is_none() || depth > focus_depth) {
                    focus_depth = depth;
                    focus = Focus {
                        node: Some(node.clone()),
                        chain: chain.clone(),
                        active: false,
                    };
                }
                let children: Vec<NodeRef> = children
                    .into_iter()
                    .filter(|c| c.bus_name == frame.bus_name && !seen.contains(c))
                    .collect();
                if depth < limits.max_depth {
                    for c in children {
                        seen.insert(c.clone());
                        queue.push_back((c, depth + 1, chain.clone()));
                    }
                } else if !children.is_empty() {
                    stats.truncated = true;
                }
            }
            Err(e) if is_frame => return Err(e),
            // A dead bus or an app that stopped answering: no point
            // visiting the rest (each call would wait its deadline).
            Err(e @ (CallError::Transport(_) | CallError::Timeout(_))) => return Err(e),
            Err(_) => {}
        }
    }
    stats.action_nodes = kept.len();
    stats.elapsed = started.elapsed();
    focus.active = frame_active;
    Ok(Walked {
        found: kept,
        stats,
        focus,
    })
}

/// The node's action names (None without the Action interface), children
/// and state. The three reads go out together (one round trip, not three).
async fn visit<T: Tree>(
    tree: &T,
    node: &NodeRef,
) -> Result<(Option<Vec<String>>, Vec<NodeRef>, u64), CallError> {
    let (ifaces, children, state) =
        tokio::join!(tree.interfaces(node), tree.children(node), tree.state(node));
    let errors = [
        ifaces.as_ref().err(),
        children.as_ref().err(),
        state.as_ref().err(),
    ];
    // A dead bus or a timeout wins over "this node is going away".
    if let Some(e) = errors
        .into_iter()
        .flatten()
        .find(|e| matches!(e, CallError::Transport(_) | CallError::Timeout(_)))
    {
        return Err(e.clone());
    }
    let actions = if ifaces?.iter().any(|i| i == IFACE_ACTION) {
        Some(tree.actions(node).await?)
    } else {
        None
    };
    Ok((actions, children?, state?))
}
