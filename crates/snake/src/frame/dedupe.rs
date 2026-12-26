//! Dedupe: which app item stands in the frame's place for a standard
//! command, and which app items are the same command twice.
//!
//! For each canonical key the strongest match wins, the first in the
//! source's order among equals (see `keys::Strength`); it moves to the
//! frame's place for that key. Every other app item stays where the app
//! put it, unless it is a true duplicate of the winner as the frame shows
//! it (the same action name, or the same keystroke and the same label; the
//! keystroke shown may be the baseline's, when the winner has none). A
//! match by keystroke or label alone can so replace a baseline item, but
//! never drop or move another app item: Chrome's Close Tab (Ctrl+W) and
//! Close Window (by its label) both stay, and so does a "Close" (Ctrl+W)
//! that closes a tab beside the app's own `win.close-window` (design.md,
//! K1-1).
//!
//! Quit is the one slot the app's item never fills: the frame always shows
//! the shell's `quit-app` builtin, which asks the app to quit through its
//! own quit action (design.md R3-3). So no other app item may show Quit
//! beside it: the winner, and any item that names the quit action or is
//! labelled just "Quit", go into the slot. A different command whose
//! label merely starts with "Quit" ("Quit Everything") stays (K1-1).

use std::collections::HashMap;

use super::keys::{baseline_of, dedupe_match, normalize_label, same_command, shown_keystroke, Baseline, Strength, QUIT};
use crate::menu::{Item, Kind};

pub(super) struct Deduped {
    /// The winner for each canonical key.
    pub(super) claimed: HashMap<&'static str, Item>,
    /// What stays of each top-level entry of the source, by index: a
    /// submenu's remaining children, or a loose top-level item itself (or
    /// nothing, when it moved or was a duplicate).
    pub(super) remaining: Vec<Vec<Item>>,
    /// Where each key's winner was: (top-level entry, child) indexes.
    pub(super) won_at: HashMap<&'static str, (usize, usize)>,
}

/// The leaves dedupe looks at in one top-level entry: a submenu's direct
/// children, or a loose top-level item itself.
fn candidates(entry: &Item) -> &[Item] {
    match entry.kind {
        Kind::Submenu => &entry.children,
        _ => std::slice::from_ref(entry),
    }
}

/// `known`: whether the frame's keystroke baselines apply (see
/// `Convention`); for an unknown app a winner is compared as it is.
pub(super) fn dedupe(top: &[Item], known: bool) -> Deduped {
    // The winner per key: (strength, top index, child index).
    let mut best: HashMap<&'static str, (Strength, usize, usize)> = HashMap::new();
    for (t, entry) in top.iter().enumerate() {
        for (c, child) in candidates(entry).iter().enumerate() {
            if let Some((key, strength)) = dedupe_match(child) {
                let pos = (strength, t, c);
                best.entry(key).and_modify(|b| *b = (*b).min(pos)).or_insert(pos);
            }
        }
    }
    let winner = |key: &'static str| {
        let (_, t, c) = best[key];
        (&candidates(&top[t])[c], t, c)
    };

    let mut remaining = Vec::with_capacity(top.len());
    for (t, entry) in top.iter().enumerate() {
        let mut kept = vec![];
        for (c, child) in candidates(entry).iter().enumerate() {
            let Some((key, strength)) = dedupe_match(child) else {
                kept.push(child.clone());
                continue;
            };
            let (won, wt, wc) = winner(key);
            let moved = (wt, wc) == (t, c);
            let duplicate = same_command(child, won) || (known && same_command(child, &as_shown(won, key)));
            if !moved && !duplicate && !(key == QUIT && shows_quit(child, strength)) {
                kept.push(child.clone());
            }
        }
        remaining.push(kept);
    }
    let claimed = best.keys().map(|&key| (key, winner(key).0.clone())).collect();
    let won_at = best.iter().map(|(&key, &(_, t, c))| (key, (t, c))).collect();
    Deduped { claimed, remaining, won_at }
}

/// Whether an item matched to Quit would show a second Quit beside the
/// frame's: it names the quit action, or is labelled just "Quit".
fn shows_quit(item: &Item, strength: Strength) -> bool {
    strength == Strength::Action || normalize_label(&item.label) == "quit"
}

/// The winner for `key` as the frame shows it: with the baseline's
/// keystroke when it shows none of its own (see `build::replace`).
fn as_shown(won: &Item, key: &str) -> Item {
    match baseline_of(key) {
        Baseline::Keys(accel) if shown_keystroke(won).is_none() => won.clone().with_accel(accel),
        _ => won.clone(),
    }
}
