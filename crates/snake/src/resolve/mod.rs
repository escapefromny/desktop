//! Menu resolution (plan: Menu resolution; M1b). For the focused app the
//! first step that applies wins, and fills the K1 frame:
//!
//! 1. a curated menu, the user's then the shipped one, whole;
//! 2. the app's exported menu (org.gtk.Menus or dbusmenu), unless it has
//!    no items (`exported`, G2): then the steps below, as if the app
//!    exported nothing, with the export watched for its fill;
//! 3. GTK3 in-tree menus through AT-SPI (G1);
//! 4. the GTK4 harvest (H1), placed with the layout table (L1), actions
//!    and enabled state live through AT-SPI (A1);
//! 5. the standard app menu (S1) plus snake's default menus.
//!
//! This module is pure: the daemon (`daemon::focus`) gathers the inputs,
//! bounded, and keeps the outcome in the frame context.

pub(crate) mod avail;
pub(crate) mod dump;
pub(crate) mod exported;
pub(crate) mod gtk3;
pub(crate) mod harvested;
pub(crate) mod placements;
mod split;

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use crate::layout::{self, LayoutInput, WindowAction};
use crate::menu::{Item, Source};
use harvested::Harvested;

/// Which resolution step won for the focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Step {
    Curated,
    Exported,
    Gtk3,
    Harvest,
    #[default]
    Standard,
}

impl Step {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Step::Curated => "curated",
            Step::Exported => "exported",
            Step::Gtk3 => "gtk3",
            Step::Harvest => "harvest",
            Step::Standard => "standard",
        }
    }
}

/// Which of steps 3 to 5 applies, from what was read of the window on
/// focus: its GTK3 menus as source menus, the harvest, and the AT-SPI
/// actions (None when not read).
pub(crate) fn pick(gtk3_menus: &[Item], harvest: Option<&Harvested>, live: Option<&BTreeSet<String>>) -> Step {
    if !gtk3_menus.is_empty() {
        Step::Gtk3
    } else if harvest_applies(harvest, live) {
        Step::Harvest
    } else {
        Step::Standard
    }
}

/// L1's menus for a GTK4 window: the commands the layout table names, from
/// the actions AT-SPI lists now (`live`, None when they could not be read)
/// plus every action the app's own `.ui` files and shortcuts know, so a
/// known command whose action is absent now is still placed, run by that
/// action, and shown disabled rather than turning into a keystroke item
/// (SKL-r2's note for M1b). The app's main menus are `placed`.
pub(crate) fn layout_menus(harvest: Option<&Harvested>, live: Option<&BTreeSet<String>>) -> Vec<Item> {
    let mut actions: Vec<WindowAction> = vec![];
    let mut add = |name: &str| {
        if !actions.iter().any(|a| a.name == name) {
            actions.push(WindowAction { name: name.into(), node: None });
        }
    };
    live.into_iter().flatten().for_each(|n| add(n));
    harvest.into_iter().flat_map(|h| &h.known).for_each(|n| add(n));
    layout::place(&LayoutInput {
        actions,
        shortcuts: harvest.map(|h| h.shortcuts.clone()).unwrap_or_default(),
        placed: harvest.map(|h| h.menus.clone()).unwrap_or_default(),
        keys: harvest.map(|h| h.keys.clone()),
    })
}

/// Whether step 4 applies: the harvest found the app's main menu, or the
/// window lists an action the layout table places. Shortcut titles alone
/// (keystroke-only items) do not make an app a GTK4 app; such an app gets
/// step 5, whose standard menu runs its exported actions.
pub(crate) fn harvest_applies(harvest: Option<&Harvested>, live: Option<&BTreeSet<String>>) -> bool {
    if harvest.is_some_and(|h| !h.menus.is_empty()) {
        return true;
    }
    let Some(live) = live.filter(|l| !l.is_empty()) else { return false };
    let placed = layout::place(&LayoutInput {
        actions: live.iter().map(|n| WindowAction { name: n.clone(), node: None }).collect(),
        shortcuts: vec![],
        placed: vec![],
        keys: None,
    });
    avail::uses(&placed, &|s: &Source| matches!(s, Source::AtspiAction { name } if live.contains(name)))
}
