//! Canonical keys for the frame's standard items, and how an app item is
//! matched to one: by its action name, or else by its keystroke and its
//! English label (see `Strength`). `dedupe` decides what a match does.

use crate::menu::Item;
use crate::model::strip_mnemonic;

pub(crate) const ABOUT: &str = "about";
pub(crate) const UPDATES: &str = "check-for-updates";
pub(crate) const PREFERENCES: &str = "preferences";
pub(crate) const QUIT: &str = "quit";
pub(crate) const CLOSE_WINDOW: &str = "close-window";
pub(crate) const UNDO: &str = "undo";
pub(crate) const REDO: &str = "redo";
pub(crate) const CUT: &str = "cut";
pub(crate) const COPY: &str = "copy";
pub(crate) const PASTE: &str = "paste";
pub(crate) const SELECT_ALL: &str = "select-all";
pub(crate) const FULLSCREEN: &str = "fullscreen";
pub(crate) const SHORTCUTS: &str = "shortcuts";
pub(crate) const HELP: &str = "help";

struct Canon {
    key: &'static str,
    /// Last segments of action names (after the last '.').
    actions: &'static [&'static str],
    /// GTK accelerators that mean this command in nearly every app.
    keystrokes: &'static [&'static str],
    /// English labels, lowercase, mnemonics and ellipses stripped.
    labels: &'static [&'static str],
}

const CANON: &[Canon] = &[
    Canon { key: ABOUT, actions: &["about", "show-about"], keystrokes: &[], labels: &["about"] },
    Canon {
        key: UPDATES,
        actions: &["check-for-updates", "check-updates", "check-for-update"],
        keystrokes: &[],
        labels: &["check for updates"],
    },
    Canon {
        key: PREFERENCES,
        actions: &["preferences", "prefs", "show-preferences", "settings"],
        keystrokes: &["<Primary>comma"],
        labels: &["preferences", "settings"],
    },
    Canon { key: QUIT, actions: &["quit"], keystrokes: &["<Primary>q"], labels: &["quit"] },
    Canon {
        key: CLOSE_WINDOW,
        actions: &["close-window"],
        keystrokes: &["<Primary>w"],
        labels: &["close window", "close"],
    },
    Canon { key: UNDO, actions: &["undo"], keystrokes: &["<Primary>z"], labels: &["undo"] },
    Canon {
        key: REDO,
        actions: &["redo"],
        keystrokes: &["<Primary><Shift>z", "<Primary>y"],
        labels: &["redo"],
    },
    Canon { key: CUT, actions: &["cut", "cut-clipboard"], keystrokes: &["<Primary>x"], labels: &["cut"] },
    Canon { key: COPY, actions: &["copy", "copy-clipboard"], keystrokes: &["<Primary>c"], labels: &["copy"] },
    Canon {
        key: PASTE,
        actions: &["paste", "paste-clipboard"],
        keystrokes: &["<Primary>v"],
        labels: &["paste"],
    },
    Canon {
        key: SELECT_ALL,
        actions: &["select-all", "select_all", "selectall"],
        keystrokes: &["<Primary>a"],
        labels: &["select all"],
    },
    Canon {
        key: FULLSCREEN,
        actions: &["fullscreen", "toggle-fullscreen"],
        keystrokes: &["F11"],
        labels: &["fullscreen", "full screen", "enter full screen", "toggle fullscreen"],
    },
    Canon {
        key: SHORTCUTS,
        actions: &["shortcuts", "show-help-overlay", "show-shortcuts", "keyboard-shortcuts"],
        keystrokes: &["<Primary>question"],
        labels: &["keyboard shortcuts", "shortcuts"],
    },
    Canon { key: HELP, actions: &["help", "show-help"], keystrokes: &["F1"], labels: &["help"] },
];

/// The frame's own item for a canonical key, which an app item matched to
/// that key replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Baseline {
    /// No frame item: About, Check for Updates, Preferences and Keyboard Shortcuts appear only
    /// when the app has them (Keyboard Shortcuts: Brandon's ruling, R2-2).
    None,
    /// A keystroke item showing this accelerator.
    Keys(&'static str),
    /// A shell builtin (Quit, Fullscreen), which has live state of its own.
    Builtin,
}

/// The frame's baseline item for `key`.
pub(crate) fn baseline_of(key: &str) -> Baseline {
    match key {
        QUIT | FULLSCREEN => Baseline::Builtin,
        CLOSE_WINDOW => Baseline::Keys("<Primary>w"),
        UNDO => Baseline::Keys("<Primary>z"),
        REDO => Baseline::Keys("<Primary><Shift>z"),
        CUT => Baseline::Keys("<Primary>x"),
        COPY => Baseline::Keys("<Primary>c"),
        PASTE => Baseline::Keys("<Primary>v"),
        SELECT_ALL => Baseline::Keys("<Primary>a"),
        HELP => Baseline::Keys("F1"),
        _ => Baseline::None,
    }
}

/// How an app item was matched to a canonical key, strongest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Strength {
    /// Its action name is the command's (`app.quit`, `win.undo`).
    Action,
    /// No action match, but both its keystroke and its label are the
    /// command's: the same item as the baseline's.
    Twin,
    /// Its English label alone names the command.
    Label,
    /// Its keystroke alone is the command's; its label names something else
    /// or nothing known. Only for commands with a baseline item (K1-8).
    Keys,
}

/// The canonical key `item` stands for, if any, and how it matched. Only
/// leaf items match. An action that names a command outside its scope
/// (`app.close` is not Close Window) is not matched to that command by its
/// keystroke or label either.
pub(crate) fn dedupe_match(item: &Item) -> Option<(&'static str, Strength)> {
    if !item.is_leaf() {
        return None;
    }
    let refused = match item.action_name() {
        Some(action) => {
            if let Some(key) = item_action_key(item) {
                return Some((key, Strength::Action));
            }
            refused_key(action)
        }
        None => None,
    };
    let allowed = |key: Option<&'static str>| key.filter(|k| Some(*k) != refused);
    let by_keys = allowed(shown_keystroke(item).and_then(keystroke_key));
    let by_label = allowed(label_key(&item.label));
    match (by_keys, by_label) {
        (Some(k), Some(l)) if k == l => Some((k, Strength::Twin)),
        (_, Some(l)) => Some((l, Strength::Label)),
        // A keystroke alone may only replace a baseline item (K1-1): for a
        // command with none (Preferences) it would move an unrelated item.
        (Some(k), None) if baseline_of(k) != Baseline::None => Some((k, Strength::Keys)),
        (Some(_), None) => None,
        (None, None) => None,
    }
}

/// The canonical key `item` stands for, if any (L1 uses it to avoid
/// placing what the app's menus already have).
pub(crate) fn dedupe_key(item: &Item) -> Option<&'static str> {
    dedupe_match(item).map(|(key, _)| key)
}

/// Whether `a` and `b` are the same command, so that one of them can go:
/// the same action name with the same target, or the same keystroke and
/// the same label.
pub(crate) fn same_command(a: &Item, b: &Item) -> bool {
    if let (Some(x), Some(y)) = (a.action_name(), b.action_name()) {
        // Radios of one action differ by their targets.
        if x == y && a.same_target(b) {
            return true;
        }
    }
    let keys = |i: &Item| shown_keystroke(i).and_then(normalize_accel);
    keys(a).is_some() && keys(a) == keys(b) && normalize_label(&a.label) == normalize_label(&b.label)
}

/// The keystroke an item runs by or shows, whichever it has.
pub(crate) fn shown_keystroke(item: &Item) -> Option<&str> {
    item.keystroke().or_else(|| Some(item.accel.as_str()).filter(|a| !a.trim().is_empty()))
}

/// The canonical key of an action name such as `app.quit` or `win.undo`.
/// A bare `close` counts as Close Window only in the window scopes: the
/// app's `win.` actions and GtkWindow's own `window.close`, which every
/// GTK4 window lists through AT-SPI.
pub(crate) fn action_key(action: &str) -> Option<&'static str> {
    let (scope, name) = action.rsplit_once('.').unwrap_or(("", action));
    if name == "close" {
        return matches!(scope, "win" | "window").then_some(CLOSE_WINDOW);
    }
    CANON.iter().find(|c| c.actions.contains(&name)).map(|c| c.key)
}

/// The canonical key `item`'s action gives it: its action's
/// ([`action_key`]), or Close Window for an app's own window-scope close
/// action that its label calls closing the window ([`titled_close`]).
pub(crate) fn item_action_key(item: &Item) -> Option<&'static str> {
    let action = item.action_name()?;
    action_key(action).or_else(|| titled_close(action, &item.label).then_some(CLOSE_WINDOW))
}

/// Whether `action` is an app's own window-scope close action
/// (`win.close-…`, a name of the app's choosing) that `title`, the app's
/// own label or dialog title for it, calls closing the window: "Close
/// Window", or "Close Window" and more ("Close Window or Tab"). One
/// titled for a tab or a document ("Close Tab", "Close document") closes
/// something else and is not Close Window (L1-2).
pub(crate) fn titled_close(action: &str, title: &str) -> bool {
    let Some(("win", name)) = action.rsplit_once('.') else { return false };
    let title = normalize_label(title);
    name.starts_with("close-") && (title == "close window" || title.starts_with("close window "))
}

/// The command an action name refuses to be: `close` outside the window
/// scope closes something else (a tab, a document, the app's dialog).
fn refused_key(action: &str) -> Option<&'static str> {
    let (scope, name) = action.rsplit_once('.').unwrap_or(("", action));
    (name == "close" && scope != "win").then_some(CLOSE_WINDOW)
}

fn keystroke_key(accel: &str) -> Option<&'static str> {
    let wanted = normalize_accel(accel)?;
    CANON
        .iter()
        .find(|c| c.keystrokes.iter().any(|k| normalize_accel(k).as_ref() == Some(&wanted)))
        .map(|c| c.key)
}

fn label_key(label: &str) -> Option<&'static str> {
    let label = normalize_label(label);
    if label.starts_with("about ") {
        return Some(ABOUT);
    }
    if label.starts_with("quit ") {
        return Some(QUIT);
    }
    CANON.iter().find(|c| c.labels.contains(&label.as_str())).map(|c| c.key)
}

/// A label for comparison: mnemonics, trailing ellipses and surrounding
/// space removed, lowercase.
pub(crate) fn normalize_label(label: &str) -> String {
    let stripped = strip_mnemonic(label);
    let trimmed = stripped.trim().trim_end_matches('…').trim_end_matches("...").trim();
    trimmed.to_lowercase()
}

/// An accelerator as a comparable (modifiers, key) pair. Accepts GTK syntax
/// (`<Primary><Shift>z`) and dbusmenu display syntax (`Ctrl+Shift+Z`).
pub(crate) fn normalize_accel(accel: &str) -> Option<(Vec<&'static str>, String)> {
    let accel = accel.trim();
    if accel.is_empty() {
        return None;
    }
    let mut mods: Vec<&'static str> = vec![];
    let key = if accel.starts_with('<') {
        let mut rest = accel;
        while let Some(stripped) = rest.strip_prefix('<') {
            let end = stripped.find('>')?;
            mods.push(modifier(&stripped[..end])?);
            rest = &stripped[end + 1..];
        }
        rest
    } else {
        let parts: Vec<&str> = accel.split('+').collect();
        let (last, rest) = parts.split_last()?;
        for m in rest {
            mods.push(modifier(m)?);
        }
        *last
    };
    if key.is_empty() {
        return None;
    }
    mods.sort_unstable();
    mods.dedup();
    Some((mods, key_name(key)))
}

fn modifier(name: &str) -> Option<&'static str> {
    match name.to_lowercase().as_str() {
        "primary" | "control" | "ctrl" => Some("ctrl"),
        "shift" => Some("shift"),
        "alt" | "mod1" => Some("alt"),
        "super" | "meta" => Some("super"),
        _ => None,
    }
}

fn key_name(key: &str) -> String {
    match key {
        "," => "comma".into(),
        "?" => "question".into(),
        "+" => "plus".into(),
        "-" => "minus".into(),
        other => other.to_lowercase(),
    }
}
