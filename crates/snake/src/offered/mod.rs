//! The ids snake offered for the current focus (S1-1, S1-3): ActivateItem
//! runs only an `(id, action)` pair snake itself sent to the extension
//! while the focus it was built for is still current. Everything else
//! (a forged id, a stale one from the previous app, an action no menu
//! shows) is refused, whatever its prefix, so the allowlists that decide
//! what a menu shows also decide what can run.

use std::collections::HashMap;

use crate::model::MenuItem;
use crate::state::FrameContext;

/// How many installed generations of one focus count as current: the
/// current one and the last refreshes before it (review FX-3). A window
/// that stays focused for hours under a chatty source (a GMenuModel app
/// whose action group changes on every selection) refreshes again and
/// again; only the newest generations can still have a menu read or a
/// click in flight, so older ones are dropped. An exact list, not a
/// range: a FocusChanged that was superseded and never installed has a
/// generation between two installed ones and must never count (S1-r7).
pub(crate) const LINEAGE_CAP: usize = 8;

/// The offered pairs of one focus and the refreshes of it.
#[derive(Debug, Default)]
pub(crate) struct Offered {
    /// The generations installed since the last focus change: the current
    /// one and those it refreshed (S1-15), the last `LINEAGE_CAP` of them.
    /// A menu read for any of them was read from this window and source,
    /// so its ids count as offered.
    lineage: Vec<u64>,
    /// Each offered pair and its keystroke fallback ("" for none). Not
    /// pruned within one focus: every pair is an id this window and
    /// source offered (a refresh keeps the same window, menu source and
    /// action groups, `is_refresh`), so keeping one runs nothing the
    /// window did not show, and the next focus change clears them all.
    /// Telling which pairs a refresh no longer offers would mean tracking
    /// each pair's generation for little gain (FX-3).
    pairs: HashMap<(String, String), String>,
}

impl Offered {
    /// A new focus: nothing offered for the old one can run any more.
    pub(crate) fn reset(&mut self, generation: u64) {
        self.lineage = vec![generation];
        self.pairs.clear();
    }

    /// A refresh of the current focus (S1-15): `generation` is current
    /// from now on, and what was offered so far still runs, as do menu
    /// reads and clicks still in flight for the generations it refreshed
    /// (S1-16), as long as they are among the last `LINEAGE_CAP`.
    pub(crate) fn advance(&mut self, generation: u64) {
        self.lineage.push(generation);
        if self.lineage.len() > LINEAGE_CAP {
            self.lineage.remove(0);
        }
    }

    /// Whether `generation` was installed since the last focus change
    /// (the offered pairs are its focus's). A superseded FocusChanged was
    /// never installed, so it never counts.
    pub(crate) fn is_current(&self, generation: u64) -> bool {
        self.lineage.contains(&generation)
    }

    /// `next` replaces `previous` as the focused context: the offered set
    /// carries over when `next` only refreshes `previous`, and is cleared
    /// otherwise.
    pub(crate) fn refocus(&mut self, previous: &FrameContext, next: &FrameContext) {
        if is_refresh(previous, next) {
            self.advance(next.generation);
        } else {
            self.reset(next.generation);
        }
    }

    /// Records every activatable item of `items`, at any depth (prefetched
    /// children included), as offered for `generation`. A reply built for
    /// a focus that is no longer current offers nothing.
    pub(crate) fn record(&mut self, generation: u64, items: &[MenuItem]) {
        if !self.is_current(generation) {
            return;
        }
        for item in items {
            if activatable(item) {
                self.pairs.insert((item.id.clone(), item.action.clone()), item.fallback_keys.clone());
            }
            self.record(generation, &item.children);
        }
    }

    /// Whether ActivateItem(`id`, `action`) was offered for `generation`,
    /// which must be the current focus or one it refreshed.
    pub(crate) fn allows(&self, generation: u64, id: &str, action: &str) -> bool {
        self.is_current(generation) && self.pairs.contains_key(&(id.to_string(), action.to_string()))
    }

    /// The keystroke an offered `a:` item falls back to when its widget
    /// action cannot be sent (A1-11), if it has one.
    pub(crate) fn fallback(&self, generation: u64, id: &str, action: &str) -> Option<String> {
        if !self.is_current(generation) {
            return None;
        }
        self.pairs.get(&(id.to_string(), action.to_string())).filter(|k| !k.is_empty()).cloned()
    }
}

/// Whether `next` is a refresh of `previous` rather than a focus change
/// (S1-15): the same window (a Mutter window id, never reused within a
/// session; 0 is no window and never matches), read from the same menu
/// source and the same exported action groups. That is everything an
/// offered id runs through: `g:`/`d:` the exported menu (its sender or bus
/// name, both unique bus names, and its paths), `x:` the action groups,
/// and `a:`/`n:` the window itself through AT-SPI. An app that restarts
/// under the same window id has a new unique name, so it is a new focus.
/// The empty context before the first focus refreshes nothing.
fn is_refresh(previous: &FrameContext, next: &FrameContext) -> bool {
    previous.generation != 0
        && previous.window_id == next.window_id
        && next.window_id != 0
        && previous.source == next.source
        && previous.actions == next.actions
}

/// An item the extension sends to ActivateItem: one with an id and an
/// action (keystroke, url and exec items run in the shell; separators,
/// submenus and builtins are not activated).
fn activatable(item: &MenuItem) -> bool {
    !item.id.is_empty()
        && !item.action.is_empty()
        && !matches!(item.item_type.as_str(), "separator" | "submenu" | "builtin")
}

#[cfg(test)]
mod tests;
