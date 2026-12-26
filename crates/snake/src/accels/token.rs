//! Reading the accelerator text an app's files give (r7 section 5).
//!
//! A shortcuts dialog lists alternatives separated by spaces
//! (`<Primary>F slash`), a `GtkShortcut` trigger separates them with `|`
//! (`<Ctrl>F|slash|KP_Divide`), and a menu `accel` attribute holds one.
//! The first alternative that survives is the app's primary key; nothing
//! is merged across alternatives. A token survives when it parses
//! ([`canonical`]: GTK modifiers then a keysym name; no ranges like
//! `<alt>0...8`, no `meta`, `hyper` or `release`) and is not an
//! unmodified printable key (`w`, `slash`, `<Shift>a`), which works only
//! while the app's view has focus and no text field does, so a menu item
//! never shows it.

use crate::layout::accel::canonical;

/// Keysyms that type nothing: unmodified, they are still real menu keys
/// (`F11`, `Delete`, `Return`).
const NON_PRINTABLE: &[&str] = &[
    "Return",
    "KP_Enter",
    "Escape",
    "Tab",
    "ISO_Left_Tab",
    "BackSpace",
    "Delete",
    "KP_Delete",
    "Insert",
    "KP_Insert",
    "Home",
    "End",
    "Page_Up",
    "Page_Down",
    "Prior",
    "Next",
    "Left",
    "Right",
    "Up",
    "Down",
    "KP_Home",
    "KP_End",
    "KP_Page_Up",
    "KP_Page_Down",
    "KP_Left",
    "KP_Right",
    "KP_Up",
    "KP_Down",
    "Print",
    "Pause",
    "Menu",
    "Help",
    "Scroll_Lock",
    "Sys_Req",
    "Break",
];

/// The shown key of `text`: the first alternative that survives, in the
/// form [`canonical`] writes. None when none does.
pub(crate) fn key(text: &str) -> Option<String> {
    key_where(text, |_| true)
}

/// [`key`], with `keep` refusing alternatives too.
pub(crate) fn key_where(text: &str, keep: impl Fn(&str) -> bool) -> Option<String> {
    tokens(text).find_map(|t| canonical(t).filter(|k| !printable_unmodified(k) && keep(k)))
}

/// Every alternative of `text` that parses, printable or not: the keys
/// an entry lists, for telling which titles share one.
pub(crate) fn all(text: &str) -> Vec<String> {
    tokens(text).filter_map(canonical).collect()
}

fn tokens(text: &str) -> impl Iterator<Item = &str> {
    // `never` is GtkShortcutTrigger's trigger that never fires.
    text.split(|c: char| c.is_whitespace() || c == '|')
        .filter(|t| !t.is_empty() && *t != "never")
}

/// Whether a canonical key types a character: no `<Primary>`, `<Alt>` or
/// `<Super>` (Shift alone still types), and a keysym that is not a
/// function, navigation or editing key.
pub(crate) fn printable_unmodified(key: &str) -> bool {
    let modified = ["<Primary>", "<Alt>", "<Super>"]
        .iter()
        .any(|m| key.contains(m));
    let sym = key.rsplit('>').next().unwrap_or(key);
    !modified && !is_function_key(sym) && !NON_PRINTABLE.contains(&sym) && !sym.starts_with("XF86")
}

fn is_function_key(sym: &str) -> bool {
    sym.strip_prefix('F')
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// Whether `key` is Escape, which a dialog binds to its own close.
pub(crate) fn is_escape(key: &str) -> bool {
    key.rsplit('>').next() == Some("Escape")
}
