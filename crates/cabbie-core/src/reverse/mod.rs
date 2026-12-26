//! The reverse lookup behind `DisplayChords`: which physical chord cabbie
//! turns into a given GTK accelerator, for one app, right now.
//!
//! ```
//! use std::sync::Arc;
//! use cabbie_config::Config;
//! use cabbie_core::reverse::{Live, display_chords};
//!
//! let live = Live::new(Arc::new(Config::default()));
//! let shown = display_chords(&live, "org.gnome.TextEditor", "gnome-text-editor", &["<Primary>w", "nope"]);
//! assert_eq!(shown, ["Cmd-W", ""]);
//! ```
//!
//! How an answer is found:
//!
//! 1. [`accel::parse`] reads each accelerator as the chord the app sees
//!    (`<Primary>w` is Ctrl-W). One that does not parse, or names
//!    something cabbie cannot type, gets `""`.
//! 2. A scratch engine is set up as the live one is ([`Live`]: config,
//!    features, settings, desktop, distro and desktop version, locks,
//!    IBus, the current keyboard and its type, state variables) with the
//!    given app focused, so its context, groups and keymaps are that app's.
//!    The live engine is never touched.
//! 3. Every chord a keyboard can press is played on it, as `cabbie test`
//!    plays a combo: each set of the Cmd, Option, Ctrl and Shift roles
//!    with each key the modmaps let through (in `remote`, where there are
//!    no roles, raw modifiers instead, see [`search`]). A chord counts
//!    when its whole output is exactly one chord: that key with exactly
//!    those modifiers, with no other key, modifier tap, pause, effect or
//!    stuck key. A macro whose steps include the chord, or a chord that
//!    only comes after an earlier key set some state, does not count. A
//!    chord whose action also sets a state variable (Cmd-F in a file
//!    manager types Ctrl-F and disarms Enter-to-rename) does count; the
//!    state is put back before the next chord. A key that reaches the app
//!    unchanged counts like any other output: in a terminal physical
//!    Ctrl-W arrives as Ctrl-W.
//! 4. A chord whose modifiers include all of another chord's on the same
//!    key, both making the same output, is left out: its extra modifiers
//!    do nothing there (in a terminal Cmd and Ctrl both send Ctrl, so
//!    Cmd-Ctrl-W is only Ctrl-W again).
//! 5. Of the chords left the best [`Rank`] wins: one with Cmd, then the
//!    fewest modifiers, then the earliest keymap in load order before the
//!    role defaults, then fixed role and key orders.
//!
//! The answer is in `cabbie test` notation, `InputCombo`'s `Display`:
//! roles in the order Cmd, Option, Ctrl, Shift, then the kernel key name
//! (`Cmd-W`, `Cmd-Shift-Z`, `Ctrl-Shift-SLASH`), which `cabbie test`
//! accepts and plays to the same output. An either-side role is played as
//! its left key, as `cabbie test` does. The one exception is the key
//! labelled Print Screen (kernel `SYSRQ`), shown as `PRINT` ([`label`]):
//! `cabbie test` plays that as KEY_PRINT, which types the same `Print`
//! keysym, and an output on KEY_PRINT counts as one on KEY_SYSRQ. Every
//! answer is `""` while cabbie is disabled or the screen does not have the
//! focus (keys pass through untouched then). The window title is taken as
//! empty, so keymaps gated on a title read it as empty.

pub mod accel;
mod keysyms;
mod live;
mod rank;
mod search;

#[cfg(test)]
mod tests;

pub use live::Live;
pub use rank::{Producer, Rank, Source, label};

use std::collections::HashSet;

/// For each of `accels`, the chord that makes it for the app `app_id` /
/// `wm_class` under `live`, or `""` when none does (see the [module
/// docs](self)). The answer has as many entries as `accels`, in order.
/// One search serves every accelerator.
pub fn display_chords<S: AsRef<str>>(
    live: &Live,
    app_id: &str,
    wm_class: &str,
    accels: &[S],
) -> Vec<String> {
    let targets: Vec<_> = accels
        .iter()
        .map(|a| accel::parse(a.as_ref()).ok())
        .collect();
    let wanted: HashSet<_> = if live.enabled && live.screen_focus {
        targets.iter().flatten().copied().collect()
    } else {
        HashSet::new()
    };
    let found = search::search(live, app_id, wm_class, &wanted);
    targets
        .iter()
        .map(|t| {
            t.and_then(|t| found.get(&t))
                .and_then(|p| p.first())
                .map_or_else(String::new, |p| p.to_string())
        })
        .collect()
}

/// Every chord that makes accelerator `accel` for the app, best first;
/// [`display_chords`] answers with the first. Empty when the accelerator
/// does not parse, cabbie is disabled or nothing makes it.
pub fn producers(live: &Live, app_id: &str, wm_class: &str, accel: &str) -> Vec<Producer> {
    let Ok(target) = accel::parse(accel) else {
        return Vec::new();
    };
    if !live.enabled || !live.screen_focus {
        return Vec::new();
    }
    let wanted = HashSet::from([target]);
    search::search(live, app_id, wm_class, &wanted)
        .remove(&target)
        .unwrap_or_default()
}
