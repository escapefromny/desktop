//! Which node runs an action: widget-scoped actions only on the focused
//! widget or its ancestors (review A1-1).
//!
//! GTK installs the text-editing actions (`clipboard.copy`,
//! `selection.select-all`, ...) as widget-class actions on *every* label,
//! entry and text view, focused or not: a header bar's title label lists
//! `selection.select-all` like the document's text view does. GTK itself
//! runs such an action (from a keystroke or a context menu) on the focus
//! widget and its ancestors only, so snake does the same: an action of a
//! widget-scoped group resolves to the focused node or its nearest
//! ancestor that lists it, never to a sibling; with no focused node
//! listing it, it is not offered, and the item's keystroke source runs.
//!
//! Other actions (`win.*`, `app.*`, an app's own widget-class groups such
//! as Text Editor's `page.*` or Loupe's `win.*` on a child) resolve on the
//! focus chain first, then on the other nodes in walk order.
//!
//! Focus, empirically (GTK 4.22 under the headless gnome-shell, with a
//! virtual keyboard): GTK reports STATE_FOCUSED on the focus widget alone,
//! and only while its window is active (frame STATE_ACTIVE). When a shell
//! surface (the overview; a shell menu takes the keyboard the same way) or
//! another window has the keyboard, no node of the window is FOCUSED. So
//! the focus is captured by the walk at `focus_in`, when the window has
//! just become active (if the walk ran before GTK marked it active, or saw
//! nothing focused, `focus_in` waits up to `Timeouts::focus_wait` and
//! reads again: review A1-10), and checked again on each read and
//! activation:
//! - the captured node is still FOCUSED: kept;
//! - the window is active but the captured node is not FOCUSED: the focus
//!   moved inside the window; it is looked up again among the kept nodes
//!   (none FOCUSED: no focused node lists widget actions, so none is
//!   offered);
//! - the window is not active (snake's own menu, a shell surface or
//!   another window holds the keyboard): the last capture made while the
//!   window was active stands. A focus move inside the window after that
//!   capture and before it lost the keyboard is not seen until the next
//!   check while it is active (the next `focus_in`, read or activation).
//!
//! GTK also ignores a widget-scoped action while its window is inactive:
//! `selection.select-all` on a text view answers true and selects nothing
//! (window actions such as `win.*` do run). So `activate` waits for the
//! window to have the keyboard again (`wait_active`; it gets it back when
//! snake's menu closes), checks the focus once more, which is then exact,
//! and only then runs a widget-scoped action. Right after the window got
//! the keyboard back, GTK sometimes drops a select-all (seen in about one
//! run in three under the harness, when the clipboard offer that follows
//! the keyboard arrived after the action); so when the window was last
//! seen inactive, `activate` lets it settle (`Timeouts::settle`) first.

use super::actions::NodeInfo;
use super::deadline::sleep;
use super::tree::{CallError, NodeRef, Tree, STATE_ACTIVE, STATE_FOCUSED};

/// Action groups that act on a widget's own content: everything GTK 4.22
/// installs as widget-class actions on focusable widgets (`clipboard`,
/// `text`, `selection`, `misc`, `menu`, `link` on GtkText, GtkTextView and
/// GtkLabel; `list`, `listitem` on list views; `color` on colour swatches;
/// read from libgtk-4.so.1), plus the groups Text Editor's text view lists
/// from GtkSourceView, libspelling and its own view class (`buffer`,
/// `spelling`, `source`).
pub const WIDGET_GROUPS: &[&str] = &[
    "clipboard",
    "text",
    "selection",
    "misc",
    "menu",
    "link",
    "list",
    "listitem",
    "color",
    "buffer",
    "spelling",
    "source",
];

/// True for an action of a widget-scoped group (`WIDGET_GROUPS`).
pub fn is_widget_scoped(name: &str) -> bool {
    name.split_once('.')
        .is_some_and(|(group, _)| WIDGET_GROUPS.contains(&group))
}

/// The captured focus of a window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Focus {
    /// The node last seen FOCUSED while the window was active.
    pub node: Option<NodeRef>,
    /// Indexes of the kept nodes that are that node or its ancestors,
    /// nearest first.
    pub chain: Vec<usize>,
    /// Whether the frame was ACTIVE when last read.
    pub active: bool,
}

/// The nodes that may run `name`, in the order to try them: the focus
/// chain (and the frame, an ancestor of every focus), then, unless the
/// action is widget-scoped, the other nodes in walk order.
pub(crate) fn candidates(name: &str, focus: &Focus, nodes: &[NodeInfo]) -> Vec<usize> {
    let mut out: Vec<usize> = focus.chain.clone();
    if nodes.first().is_some_and(|n| n.depth == 0) && !out.contains(&0) {
        out.push(0);
    }
    if !is_widget_scoped(name) {
        out.extend((0..nodes.len()).filter(|i| !focus.chain.contains(i) && *i != 0));
    }
    out
}

/// Checks the captured focus against the live states (see the module
/// doc), updating `focus`. One GetState on the frame and one on the
/// captured node; a scan of the kept nodes only when the focus moved
/// inside the active window.
pub(crate) async fn revalidate<T: Tree>(
    tree: &T,
    frame: &NodeRef,
    nodes: &[NodeInfo],
    ancestors: &[Vec<usize>],
    focus: &mut Focus,
) -> Result<(), CallError> {
    let (frame_state, node_state) = tokio::join!(tree.state(frame), async {
        match &focus.node {
            Some(n) => Some(tree.state(n).await),
            None => None,
        }
    });
    match node_state {
        Some(Ok(s)) if s & STATE_FOCUSED != 0 => {
            focus.active = frame_state? & STATE_ACTIVE != 0;
            return Ok(());
        }
        Some(Err(e @ (CallError::Transport(_) | CallError::Timeout(_)))) => return Err(e),
        // The captured node went away: nothing is focused that we know of.
        Some(Err(_)) => *focus = Focus::default(),
        _ => {}
    }
    focus.active = frame_state? & STATE_ACTIVE != 0;
    if !focus.active {
        return Ok(());
    }
    *focus = Focus {
        active: true,
        ..Focus::default()
    };
    for (i, info) in nodes.iter().enumerate() {
        match tree.state(&info.node).await {
            Ok(s) if s & STATE_FOCUSED != 0 => {
                let mut chain = vec![i];
                chain.extend(&ancestors[i]);
                *focus = Focus {
                    node: Some(info.node.clone()),
                    chain,
                    active: true,
                };
            }
            Ok(_) => {}
            Err(e @ (CallError::Transport(_) | CallError::Timeout(_))) => return Err(e),
            Err(_) => {}
        }
    }
    Ok(())
}

/// Waits until the frame reports ACTIVE, polling every 20 ms for at most
/// `limit`. False if it never did.
pub(crate) async fn wait_active<T: Tree>(
    tree: &T,
    frame: &NodeRef,
    limit: std::time::Duration,
) -> Result<bool, CallError> {
    let started = std::time::Instant::now();
    loop {
        if tree.state(frame).await? & STATE_ACTIVE != 0 {
            return Ok(true);
        }
        if started.elapsed() >= limit {
            return Ok(false);
        }
        sleep(std::time::Duration::from_millis(20)).await;
    }
}
