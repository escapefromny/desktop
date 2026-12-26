//! snake's internal menu model: what every source (exported menus, curated
//! configs, and later AT-SPI and harvested menus) is turned into before the
//! frame places it. The wire `MenuItem` is only produced at the end, by
//! `wire::to_wire`, once a source has been chosen for each item.

pub(crate) mod avail;
pub(crate) mod wire;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_shown;
#[cfg(test)]
mod tests_target;

use crate::gmenu::Target;

/// What an item is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    Item,
    Separator,
    Submenu,
    /// Run by the shell, not the daemon (window management, Hide, Hide
    /// Others, Show All, Quit, fullscreen, and the AppName hook's place).
    Builtin(String),
}

/// One way to run an item, in the plan's order of preference.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Source {
    /// An exported GTK action called through org.gtk.Actions (S1, M1):
    /// its scoped name (`app.quit`) and, for an action with a parameter,
    /// the target as text (see `actions::value::parse_target`).
    GtkAction { name: String, target: Option<String> },
    /// A window action through AT-SPI (A1).
    AtspiAction { name: String },
    /// A GTK3 in-tree menu node through AT-SPI (G1).
    Gtk3Node { path: String },
    /// A synthesized keystroke, in GTK accelerator syntax.
    Keys { accel: String },
    Url(String),
    Exec(String),
    /// An item of the app's exported GMenuModel, run by its action name
    /// and, for an item with a target (a radio such as Calculator's
    /// `win.mode` 'basic'), that target with its type, passed as the
    /// action's parameter only as that type (RB-6).
    GMenu { action: String, target: Option<Target> },
    /// An item of the app's dbusmenu, run by its item id.
    Dbusmenu { id: i32 },
}

/// The frame menu a source's top-level menu belongs to, when the source
/// says so: curated menus tag each menu with its role (M1). `Own` is an
/// app menu of its own, between View and Window; `App` puts its items in
/// the AppName menu (a curated menu's tag only: the human's placement).
/// `Untitled` is a menu with no title of its own (a harvested menu's
/// items with no role, the gtk4-menus module's `x-efny-role` =
/// `untitled`, and what has no role in its primary menu, marked `app`):
/// never a top-level; its app-level commands go to their places one by
/// one and its sections are placed by vote (`frame::untitled`).
/// `primary` when it comes from the app's primary menu: reported
/// (`snake dump --placements`), and on the gtk4-menus module's top-level
/// menu it is the `app` mark, which `resolve::exported::marked_menus`
/// splits as the harvest's primary menu (`resolve::split`); the frame
/// places an untitled menu the same either way. Untagged menus get
/// their role detected by the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuRole {
    App,
    File,
    Edit,
    View,
    Window,
    Help,
    Own,
    Untitled { primary: bool },
}

/// A checkmark or radio item and whether it is on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Toggle {
    Check(bool),
    Radio(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    pub(crate) label: String,
    /// The item's own accelerator (GTK or dbusmenu syntax): the one the
    /// app or a curated menu gives it, shown next to the label. Never a
    /// guessed or conventional keystroke: those live only in a
    /// `Source::Keys`, shown when that source runs the item (R2-1).
    pub(crate) accel: String,
    pub(crate) kind: Kind,
    pub(crate) children: Vec<Item>,
    /// Ways to run the item, most preferred first.
    pub(crate) sources: Vec<Source>,
    pub(crate) toggle: Option<Toggle>,
    /// The enabled state the source reported when the item was read.
    pub(crate) enabled: bool,
    /// For a submenu served lazily by its source: its `g:` or `d:` id.
    pub(crate) submenu_id: String,
    /// Where the item came from, for debugging ("gmenu", "baseline", ...).
    pub(crate) provenance: String,
    /// For a top-level menu: its frame menu, if its source tagged it.
    pub(crate) role: Option<MenuRole>,
}

impl Item {
    fn new(kind: Kind, label: &str) -> Self {
        Item {
            label: label.into(),
            accel: String::new(),
            kind,
            children: vec![],
            sources: vec![],
            toggle: None,
            enabled: true,
            submenu_id: String::new(),
            provenance: String::new(),
            role: None,
        }
    }

    #[allow(clippy::self_named_constructors)]
    pub(crate) fn item(label: &str) -> Self {
        Self::new(Kind::Item, label)
    }

    pub(crate) fn separator() -> Self {
        Self::new(Kind::Separator, "")
    }

    pub(crate) fn submenu(label: &str, children: Vec<Item>) -> Self {
        Item {
            children,
            ..Self::new(Kind::Submenu, label)
        }
    }

    pub(crate) fn builtin(name: &str, label: &str) -> Self {
        Self::new(Kind::Builtin(name.into()), label)
    }

    /// An item run by a keystroke, which is also shown as its accelerator.
    pub(crate) fn keys(label: &str, accel: &str) -> Self {
        Self::item(label).with_accel(accel).with_source(Source::Keys {
            accel: accel.into(),
        })
    }

    pub(crate) fn with_source(mut self, source: Source) -> Self {
        self.sources.push(source);
        self
    }

    pub(crate) fn with_accel(mut self, accel: &str) -> Self {
        self.accel = accel.into();
        self
    }

    pub(crate) fn with_provenance(mut self, provenance: &str) -> Self {
        self.provenance = provenance.into();
        self
    }

    pub(crate) fn with_role(mut self, role: MenuRole) -> Self {
        self.role = Some(role);
        self
    }

    pub(crate) fn is_separator(&self) -> bool {
        self.kind == Kind::Separator
    }

    pub(crate) fn is_leaf(&self) -> bool {
        self.kind == Kind::Item
    }

    /// The app action name behind the item, if any source names one.
    pub(crate) fn action_name(&self) -> Option<&str> {
        match self.action_source()? {
            Source::GMenu { action: name, .. } | Source::GtkAction { name, .. } | Source::AtspiAction { name } => {
                Some(name.as_str())
            }
            _ => None,
        }
    }

    /// The target its action runs with, from the source `action_name`
    /// names: the value of a radio item, for instance.
    pub(crate) fn action_target(&self) -> Option<&str> {
        match self.action_source()? {
            Source::GMenu { target, .. } => target.as_ref().map(|t| t.text.as_str()),
            Source::GtkAction { target, .. } => target.as_deref(),
            _ => None,
        }
    }

    /// Whether `other`'s action runs with the same target as this item's:
    /// the same text and, for two GMenuModel targets, the same type (the
    /// string '2' is no int32 2).
    pub(crate) fn same_target(&self, other: &Item) -> bool {
        fn sig(i: &Item) -> Option<&str> {
            match i.action_source() {
                Some(Source::GMenu { target: Some(t), .. }) => Some(t.sig.as_str()),
                _ => None,
            }
        }
        self.action_target() == other.action_target()
            && !matches!((sig(self), sig(other)), (Some(a), Some(b)) if a != b)
    }

    /// The first source that names an app action.
    fn action_source(&self) -> Option<&Source> {
        self.sources.iter().find(|s| match s {
            Source::GMenu { action: name, .. } | Source::GtkAction { name, .. } | Source::AtspiAction { name } => {
                !name.is_empty()
            }
            _ => false,
        })
    }

    /// The keystroke the item can be run by, if it has one.
    pub(crate) fn keystroke(&self) -> Option<&str> {
        self.sources.iter().find_map(|s| match s {
            Source::Keys { accel } if !accel.is_empty() => Some(accel.as_str()),
            _ => None,
        })
    }
}
