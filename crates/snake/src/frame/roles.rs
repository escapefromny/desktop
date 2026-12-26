//! Which frame menu a source's top-level menu belongs to.
//!
//! The action names inside decide first (a table of action names per role;
//! the majority wins, a tie goes to the role whose usual place is nearest
//! the menu's position), then the label with mnemonics stripped, compared
//! against the English names. Labels alone break for non-English users,
//! which is why actions come first. A menu with neither is an app menu.
//! A menu its source tagged with a role (curated menus, M1) is not
//! detected: the tag decides.

use super::keys::normalize_label;
use crate::menu::{Item, MenuRole};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Role {
    File,
    Edit,
    View,
    Window,
    Help,
}

pub(crate) const MERGE_ROLES: [Role; 5] = [Role::File, Role::Edit, Role::View, Role::Window, Role::Help];

impl Role {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Role::File => "file",
            Role::Edit => "edit",
            Role::View => "view",
            Role::Window => "window",
            Role::Help => "help",
        }
    }

    pub(crate) fn english(self) -> &'static str {
        match self {
            Role::File => "File",
            Role::Edit => "Edit",
            Role::View => "View",
            Role::Window => "Window",
            Role::Help => "Help",
        }
    }
}

const FILE: &[&str] = &[
    "new", "new-window", "new-document", "new-tab", "open", "open-file", "open-recent",
    "open-location", "save", "save-as", "save-all", "save-copy", "export", "export-as",
    "import", "print", "print-preview", "page-setup", "close", "close-tab", "close-window",
    "close-all", "revert",
];
const EDIT: &[&str] = &[
    "undo", "redo", "cut", "copy", "paste", "cut-clipboard", "copy-clipboard",
    "paste-clipboard", "paste-special", "delete", "select-all", "select_all", "selectall",
    "select-none", "unselect-all", "find", "find-next", "find-prev", "find-previous",
    "find-replace", "replace", "search", "duplicate", "begin-search", "begin-replace",
];
const VIEW: &[&str] = &[
    "zoom-in", "zoom-out", "zoom-reset", "zoom-normal", "zoom-original", "reset-zoom",
    "fullscreen", "toggle-fullscreen", "show-sidebar", "toggle-sidebar", "sidebar",
    "show-toolbar", "show-statusbar", "show-hidden-files", "show-hidden", "reload", "refresh",
    "unfullscreen", "leave-fullscreen", "presentation", "night-mode", "rotate-left", "rotate-right",
];
const WINDOW: &[&str] = &[
    "minimize", "next-tab", "previous-tab", "prev-tab", "tab-next", "tab-previous",
    "move-tab-left", "move-tab-right", "detach-tab", "tab-overview",
];
const HELP: &[&str] = &[
    "help", "show-help", "contents", "show-help-overlay", "shortcuts", "show-shortcuts",
    "keyboard-shortcuts", "report-bug", "report-issue", "homepage", "website",
];

/// The role an action name votes for, by its last segment.
pub(crate) fn action_role(action: &str) -> Option<Role> {
    let name = action.rsplit('.').next().unwrap_or(action);
    [(Role::File, FILE), (Role::Edit, EDIT), (Role::View, VIEW), (Role::Window, WINDOW), (Role::Help, HELP)]
        .into_iter()
        .find(|(_, names)| names.contains(&name))
        .map(|(role, _)| role)
}

/// The role an English menu label names, if any.
pub(crate) fn label_role(label: &str) -> Option<Role> {
    let label = normalize_label(label);
    MERGE_ROLES.into_iter().find(|r| r.key() == label)
}

/// The frame role a source's tag names: none for an app menu of its own
/// (`Own`), for AppName (`App`, which the builder places itself) or for an
/// untitled menu (placed section by section, `frame::untitled`).
pub(crate) fn tagged(tag: MenuRole) -> Option<Role> {
    match tag {
        MenuRole::File => Some(Role::File),
        MenuRole::Edit => Some(Role::Edit),
        MenuRole::View => Some(Role::View),
        MenuRole::Window => Some(Role::Window),
        MenuRole::Help => Some(Role::Help),
        MenuRole::App | MenuRole::Own | MenuRole::Untitled { .. } => None,
    }
}

/// The source's tag for a frame role.
pub(crate) fn tag(role: Role) -> MenuRole {
    match role {
        Role::File => MenuRole::File,
        Role::Edit => MenuRole::Edit,
        Role::View => MenuRole::View,
        Role::Window => MenuRole::Window,
        Role::Help => MenuRole::Help,
    }
}

/// The role of `menu`, the `index`th of the source's `count` top-level menus.
pub(crate) fn detect(menu: &Item, index: usize, count: usize) -> Option<Role> {
    let mut votes: Vec<(Role, usize)> = vec![];
    for child in menu.children.iter().filter(|c| c.is_leaf()) {
        if let Some(role) = child.action_name().and_then(action_role) {
            match votes.iter_mut().find(|(r, _)| *r == role) {
                Some((_, n)) => *n += 1,
                None => votes.push((role, 1)),
            }
        }
    }
    let Some(best) = votes.iter().map(|(_, n)| *n).max() else {
        return label_role(&menu.label);
    };
    let tied: Vec<Role> = votes.iter().filter(|(_, n)| *n == best).map(|(r, _)| *r).collect();
    tied.into_iter().min_by_key(|r| (usual_place(*r, count).abs_diff(index), *r))
}

/// Where a role's menu usually sits among an app's `count` menus.
fn usual_place(role: Role, count: usize) -> usize {
    match role {
        Role::File => 0,
        Role::Edit => 1,
        Role::View => 2,
        Role::Window => count.saturating_sub(2),
        Role::Help => count.saturating_sub(1),
    }
}
