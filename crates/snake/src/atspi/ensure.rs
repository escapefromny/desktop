//! Mapping a window and walking its frame, into the window's cache slot.

use std::collections::HashMap;
use std::sync::Mutex;

use super::actions::{union, ActionSnapshot, NodeInfo, ReadTiming};
use super::cache::{Cache, Entry};
use super::client::{ms, AtspiClient};
use super::map::{find_apps, find_frame, FrameMatch, WindowInfo};
use super::tree::{CallError, Tree};
use super::walk::{walk, WalkStats};
use super::AtspiError;

/// A failed call outside a cached node's read, as the caller sees it.
pub(crate) fn call_err(context: &str, e: CallError) -> AtspiError {
    match e {
        CallError::Transport(m) => AtspiError::Bus(m),
        CallError::Timeout(m) => AtspiError::Timeout(m),
        other => AtspiError::Call(format!("{context}: {other}")),
    }
}

/// The window's app (by pid only) and frame (`map.rs`), using and filling
/// `cache`'s pid map. The cache is locked only around the pid lookups,
/// never across a call into an app. Shared by A1 and the GTK3 client.
pub(crate) async fn map_window<T: Tree, E>(
    tree: &T,
    cache: &Mutex<Cache<E>>,
    win: &WindowInfo,
) -> Result<FrameMatch, AtspiError> {
    let before = tree.generation();
    let mut pids: HashMap<String, u32> = cache.lock().unwrap().pids(before);
    let apps = find_apps(tree, &mut pids, win.pid, &win.app_id).await;
    // The first call connects (generation 0 → 1); after a reconnect in
    // between, what was learned mixes two buses and is dropped.
    let now = tree.generation();
    if now == before || before == 0 {
        cache.lock().unwrap().learn_pids(now, pids);
    }
    find_frame(tree, &apps?, &win.title).await
}

/// A walk of a window, not yet in the cache: the entry, the action lists
/// of its kept nodes (in order) and the walk's stats.
pub(crate) struct Walked {
    pub entry: Entry,
    pub lists: Vec<Vec<String>>,
    pub stats: WalkStats,
}

impl Walked {
    /// The snapshot of this walk, from its lists and the entry's focus.
    pub fn snapshot(&self) -> ActionSnapshot {
        let (actions, skipped) = union(&self.lists, &self.entry.focus, &self.entry.nodes);
        ActionSnapshot {
            actions,
            nodes: self.entry.nodes.clone(),
            walk: Some(self.stats.clone()),
            read: ReadTiming::default(),
            skipped,
            focus: self.entry.focus.node.clone(),
        }
    }
}

impl<T: Tree> AtspiClient<T> {
    /// Maps and walks the window into `slot` unless it holds a valid entry.
    /// After a walk, returns the snapshot built from the lists the walk
    /// read. Called with the window's slot locked; the cache map itself is
    /// locked only around the pid lookups.
    pub(crate) async fn ensure(
        &self,
        slot: &mut Option<Entry>,
        win: &WindowInfo,
    ) -> Result<Option<ActionSnapshot>, AtspiError> {
        let tree = self.timed();
        tree.ready().await.map_err(|e| call_err("connecting", e))?;
        if slot.as_ref().is_some_and(|e| e.valid(tree.generation())) {
            return Ok(None);
        }
        *slot = None;
        let walked = self.walk_window(win).await?;
        let snap = walked.snapshot();
        *slot = Some(walked.entry);
        Ok(Some(snap))
    }

    /// Maps and walks the window (connected first), touching no slot: the
    /// new entry, its lists and stats.
    pub(crate) async fn walk_window(&self, win: &WindowInfo) -> Result<Walked, AtspiError> {
        self.timed()
            .ready()
            .await
            .map_err(|e| call_err("connecting", e))?;
        // Mapping and walking together: `Timeouts::walk` (A1-12).
        let tree = self.timed_for(self.timeouts.walk, "map and walk");
        let FrameMatch { frame, exact } = map_window(&tree, &self.cache, win).await?;
        let walked = walk(&tree, &frame, self.limits)
            .await
            .map_err(|e| call_err(&format!("walking {frame}"), e))?;
        let (stats, focus) = (walked.stats, walked.focus);
        let nodes: Vec<NodeInfo> = walked
            .found
            .iter()
            .map(|f| NodeInfo {
                node: f.node.clone(),
                depth: f.depth,
            })
            .collect();
        let ancestors: Vec<Vec<usize>> = walked.found.iter().map(|f| f.ancestors.clone()).collect();
        let lists: Vec<Vec<String>> = walked.found.into_iter().map(|f| f.actions).collect();
        let walked = Walked {
            entry: Entry {
                // The refs belong to the connection the walk used.
                generation: tree.generation(),
                frame,
                exact,
                nodes,
                ancestors,
                focus,
            },
            lists,
            stats,
        };
        let (snap, stats) = (walked.snapshot(), &walked.stats);
        println!(
            "[atspi] walked {}{}: {} nodes visited, {} kept, {} actions, focus {} in {:.2} ms{}",
            walked.entry.frame,
            if exact {
                ""
            } else {
                " (title differs: not cached)"
            },
            stats.visited,
            stats.action_nodes,
            snap.actions.len(),
            snap.focus
                .as_ref()
                .map_or("unknown".into(), |n| n.to_string()),
            ms(stats.elapsed),
            if stats.truncated { " (truncated)" } else { "" }
        );
        Ok(walked)
    }
}
