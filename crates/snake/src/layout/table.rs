//! The layout table: every command L1 may place, by action name and by
//! shortcut title. Anything not named here stays out of the menus.
//!
//! An action pattern is either an exact name (`page.move-left`) or `*.` and
//! a last segment (`*.save` matches `page.save`, `doc.save`, `win.save`).
//! Patterns are tried in order, so the first present action wins
//! (`*.toggle-fullscreen` before `*.fullscreen`). Prefix-agnostic patterns
//! are used only for names whose meaning does not depend on the prefix;
//! names that do (clipboard and text editing, tab moves) are exact.
//!
//! Titles are shortcuts-dialog titles, compared after `normalize_label`
//! (lowercase, no mnemonic, no trailing ellipsis). They include the
//! wording of the spike apps (Text Editor, Loupe, Papers).

use crate::accels::AppKeys;
use crate::frame::keys::{titled_close, CLOSE_WINDOW};
use crate::frame::roles::Role;

pub(crate) struct Entry {
    pub(crate) role: Role,
    pub(crate) label: &'static str,
    /// Action patterns, most preferred first.
    pub(crate) actions: &'static [&'static str],
    /// Normalized shortcut titles that mean this command.
    pub(crate) titles: &'static [&'static str],
    /// The accelerator used when no shortcut title gives one; "" for none.
    pub(crate) accel: &'static str,
    /// Run by the keystroke before the action: GTK leaves `clipboard.cut`
    /// and `clipboard.copy` listed with nothing selected, so their presence
    /// does not mean they can run (P0.6).
    pub(crate) keys_first: bool,
    /// Placed only with its action and run by it alone: no keystroke
    /// source, no keystroke-only item (Keyboard Shortcuts, R2-2). A
    /// shortcut title still gives the app's own accelerator to show.
    pub(crate) action_only: bool,
}

const fn e(
    role: Role,
    label: &'static str,
    actions: &'static [&'static str],
    titles: &'static [&'static str],
    accel: &'static str,
) -> Entry {
    Entry { role, label, actions, titles, accel, keys_first: false, action_only: false }
}

const fn keys_first(entry: Entry) -> Entry {
    Entry { keys_first: true, ..entry }
}

const fn action_only(entry: Entry) -> Entry {
    Entry { action_only: true, ..entry }
}

use Role::{Edit, File, Help, View, Window};

/// In menu order within each role.
pub(crate) const TABLE: &[Entry] = &[
    // File
    e(File, "New Document", &["session.new-draft", "*.new-document"], &["new document"], ""),
    e(File, "New Window", &["*.new-window"], &["new window"], ""),
    e(
        File,
        "Open…",
        &["*.open"],
        &["open", "open file", "open document", "browse to open document"],
        "<Primary>o",
    ),
    e(File, "Save", &["*.save"], &["save"], "<Primary>s"),
    e(File, "Save As…", &["*.save-as"], &["save as"], "<Primary><Shift>s"),
    e(File, "Print…", &["*.print"], &["print", "print document", "print current document"], "<Primary>p"),
    e(File, "Close Tab", &["win.close-current-page", "*.close-tab"], &["close tab", "close document"], ""),
    e(
        File,
        "Close Window",
        &["window.close", "win.close", "*.close-window"],
        &["close window", "close current document window"],
        "",
    ),
    // Edit
    e(Edit, "Undo", &["text.undo", "*.undo"], &["undo", "undo previous command"], "<Primary>z"),
    e(Edit, "Redo", &["text.redo", "*.redo"], &["redo", "redo previous command"], "<Primary><Shift>z"),
    keys_first(e(Edit, "Cut", &["clipboard.cut"], &["cut", "cut selected text to clipboard"], "<Primary>x")),
    keys_first(e(Edit, "Copy", &["clipboard.copy"], &["copy", "copy selected text to clipboard"], "<Primary>c")),
    e(Edit, "Paste", &["clipboard.paste"], &["paste", "paste text from clipboard"], "<Primary>v"),
    e(Edit, "Select All", &["selection.select-all", "*.select-all"], &["select all"], "<Primary>a"),
    e(Edit, "Find…", &["page.begin-search", "*.find"], &["find", "search within the document"], "<Primary>f"),
    e(
        Edit,
        "Find and Replace…",
        &["page.begin-replace", "*.find-replace"],
        &["find and replace", "search and replace within the document"],
        "",
    ),
    e(
        Edit,
        "Emoji & Symbols",
        &["misc.insert-emoji"],
        &["insert emoji", "insert emoji into document"],
        "<Primary>period",
    ),
    e(Edit, "Preferences", &["*.show-preferences", "*.preferences"], &["preferences", "show preferences"], ""),
    // View
    e(View, "Zoom In", &["*.zoom-in"], &["zoom in"], "<Primary>plus"),
    e(View, "Zoom Out", &["*.zoom-out"], &["zoom out"], "<Primary>minus"),
    e(
        View,
        "Actual Size",
        &["*.zoom-reset", "*.reset-zoom", "*.zoom-normal", "*.zoom-original"],
        &["actual size", "reset zoom", "normal size", "original scale"],
        "<Primary>0",
    ),
    e(
        View,
        "Fullscreen",
        &["*.toggle-fullscreen", "*.fullscreen"],
        &["fullscreen", "full screen", "toggle fullscreen"],
        "F11",
    ),
    // Window
    e(Window, "Next Tab", &["*.next-tab"], &["next tab", "move to next tab"], "<Primary>Page_Down"),
    e(Window, "Previous Tab", &["*.previous-tab"], &["previous tab", "move to previous tab"], "<Primary>Page_Up"),
    e(
        Window,
        "Move Tab Left",
        &["page.move-left", "*.move-tab-left"],
        &["move tab left", "reorder before previous tab"],
        "",
    ),
    e(
        Window,
        "Move Tab Right",
        &["page.move-right", "*.move-tab-right"],
        &["move tab right", "reorder after next tab"],
        "",
    ),
    e(
        Window,
        "Move Tab to New Window",
        &["page.move-to-new-window", "*.detach-tab"],
        &["move tab to new window", "move document to new window"],
        "",
    ),
    // Help
    action_only(e(
        Help,
        "Keyboard Shortcuts",
        &["*.show-help-overlay", "*.shortcuts", "*.show-shortcuts"],
        &["keyboard shortcuts", "show keyboard shortcuts"],
        "",
    )),
    e(Help, "Help", &["*.help", "*.show-help"], &["help", "show help", "open help"], "F1"),
    e(Help, "About", &["*.about", "*.show-about"], &[], ""),
];

/// Last segments that are never placed, whatever the table says: commands
/// that destroy data, end processes or power hardware off, and editing
/// commands that act on a selection. A guard behind the allowlist, so a
/// future prefix-agnostic pattern cannot let one through. They still appear
/// when the app's own menu puts them there; L1 just never adds them.
const DENIED: &[&str] = &[
    "kill", "kill-app", "kill-process", "kill-app-process", "halt", "halt-process",
    "end-process", "stop-process", "terminate", "power-off", "poweroff", "shutdown",
    "reboot", "format", "format-disk", "format-partition", "wipe", "erase", "trash",
    "move-to-trash", "treeview-trash", "empty-trash", "delete", "delete-permanently",
    "delete-permanently-shortcut", "remove", "discard", "infobar-discard-changes",
    "close-other-pages", "close-all", "revert", "rename",
];

/// Whether `action` must never be placed by L1.
pub(crate) fn denied(action: &str) -> bool {
    let name = last_segment(action);
    DENIED.contains(&name) || name.starts_with("delete-") || name.starts_with("kill-")
}

pub(crate) fn last_segment(action: &str) -> &str {
    action.rsplit('.').next().unwrap_or(action)
}

/// Whether `action` matches `pattern` (`*.name` or an exact name). `*.name`
/// matches `scope.name` for one non-empty scope without dots (`win`, `page`,
/// `doc`): a bare `name`, `.name` or `a.b.name` is not such a name.
pub(crate) fn matches(pattern: &str, action: &str) -> bool {
    match pattern.strip_prefix("*.") {
        Some(name) => action.split_once('.').is_some_and(|(scope, last)| !scope.is_empty() && last == name),
        None => pattern == action,
    }
}

impl Entry {
    /// Whether this entry names `action`, and it is not denied.
    pub(crate) fn names(&self, action: &str) -> bool {
        !denied(action) && self.actions.iter().any(|p| matches(p, action))
    }
}

/// For Close Window: an app's own window-scope close action (`win.close-…`)
/// whose shortcuts-dialog title calls it closing the window ("Close Window
/// or Tab"), which runs the app's own close and carries its key, before
/// GtkWindow's `window.close`. One the app calls closing something else
/// (a tab, a document) is not Close Window (L1-2).
pub(super) fn titled_close_action<'a>(entry: &Entry, known: &'a [(String, String)], keys: &AppKeys) -> Option<&'a (String, String)> {
    if super::entry_key(entry) != Some(CLOSE_WINDOW) {
        return None;
    }
    known
        .iter()
        .find(|(name, _)| !denied(name) && keys.dialog_titles(name).iter().any(|t| titled_close(name, t)))
}
