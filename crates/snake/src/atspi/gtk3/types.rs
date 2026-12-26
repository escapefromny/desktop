//! G1's output: plain menus read from a GTK3 window's accessible tree.
//! No dependency on the frame (K1) model; see `mod.rs` for the conversion.

use crate::atspi::NodeRef;

/// AT-SPI roles G1 looks at (numeric; GTK reports names inconsistently).
pub(crate) mod role {
    pub const CHECK_BOX: u32 = 7;
    pub const CHECK_MENU_ITEM: u32 = 8;
    pub const COMBO_BOX: u32 = 11;
    pub const FILLER: u32 = 20;
    pub const LABEL: u32 = 29;
    pub const LIST: u32 = 31;
    pub const LIST_ITEM: u32 = 32;
    pub const MENU: u32 = 33;
    pub const MENU_BAR: u32 = 34;
    pub const MENU_ITEM: u32 = 35;
    pub const PAGE_TAB: u32 = 37;
    pub const PAGE_TAB_LIST: u32 = 38;
    pub const PANEL: u32 = 39;
    pub const POPUP_MENU: u32 = 41;
    pub const PUSH_BUTTON: u32 = 43;
    pub const RADIO_BUTTON: u32 = 44;
    pub const RADIO_MENU_ITEM: u32 = 45;
    pub const SEPARATOR: u32 = 50;
    pub const TABLE: u32 = 55;
    pub const TABLE_CELL: u32 = 56;
    pub const TEAROFF_MENU_ITEM: u32 = 59;
    pub const TERMINAL: u32 = 60;
    pub const TEXT: u32 = 61;
    pub const TOGGLE_BUTTON: u32 = 62;
    pub const TOOL_BAR: u32 = 63;
    pub const TREE: u32 = 65;
    pub const TREE_TABLE: u32 = 66;
    pub const DOCUMENT_FRAME: u32 = 82;
    pub const LIST_BOX: u32 = 98;
    pub const TITLE_BAR: u32 = 104;
}

/// AT-SPI state bits (`GetState` as one u64: word 0 | word 1 << 32).
pub(crate) mod state {
    pub const CHECKED: u64 = 1 << 4;
    pub const DEFUNCT: u64 = 1 << 6;
    pub const ENABLED: u64 = 1 << 8;
    pub const SENSITIVE: u64 = 1 << 24;
}

/// `RelationType` POPUP_FOR: a GTK3 popover names the button it pops up for.
pub(crate) const RELATION_POPUP_FOR: u32 = 15;

/// Prefix of a G1 item id on the wire (design.md: `n:`).
pub const ID_PREFIX: &str = "n:";

/// The wire id of an item: `n:` + its AT-SPI path. The bus name is not in
/// the id: activation is always for a given window, whose app it is.
pub fn item_id(node: &NodeRef) -> String {
    format!("{ID_PREFIX}{}", node.path)
}

/// The AT-SPI path in an `n:` id.
pub fn parse_item_id(id: &str) -> Option<&str> {
    id.strip_prefix(ID_PREFIX).filter(|p| p.starts_with('/'))
}

/// Where a menu was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuOrigin {
    /// A popover menu (GtkPopoverMenu, or a popover holding only menu-like
    /// buttons), hidden or shown, popping up for `owner`: always a menu
    /// button (TOGGLE_BUTTON in GTK3) in a header bar, title bar or
    /// toolbar (G1-11). A popover on any other widget is never read
    /// (G1-8).
    Popover {
        owner: NodeRef,
        popover: NodeRef,
        /// The GtkStack holding the pages, when the tree shows one (a
        /// model-built GtkPopoverMenu); `page` is its visible child, the
        /// page that was read. A hand-built GtkPopoverMenu has none: `page`
        /// is its main page, its submenus attached up front.
        stack: Option<NodeRef>,
        page: NodeRef,
    },
    /// A top-level menu of a GtkMenuBar (the bar's MENU child).
    MenuBar { bar: NodeRef, menu: NodeRef },
    /// A menu button's GtkMenu, the button in a header bar, title bar or
    /// toolbar (G1-11). GTK 3.24 lists its items directly under the button
    /// (TOGGLE_BUTTON), so `menu` is the button, like `owner`.
    Menu { owner: NodeRef, menu: NodeRef },
}

/// One prebuilt menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gtk3Menu {
    /// Popover: the owning button's description (GTK3 sets it from the
    /// tooltip), else its name, else the popover's name. Menu bar menu:
    /// its own name. Menu button's GtkMenu: the button's description, else
    /// its name. The tooltip comes first because GTK3 names a menu button
    /// with no label or accessible name "Menu" (G1-12). So a menu button
    /// with a visible label and a tooltip is titled by the tooltip, not
    /// its label: GTK3 shows no locale-independent sign of the label
    /// (G1-13, `mod.rs`). Empty only when the app gives no tooltip and no
    /// name, which GTK3 never does for a menu button: it names it "Menu"
    /// (`title_from_name`).
    pub title: String,
    /// The title is a menu button's accessible name (no tooltip): GTK's
    /// own "Menu" (translated) when the app named nothing, which
    /// `resolve::gtk3` reads as no title (`default_name.rs`, RB2-1).
    /// False for a menu bar's menu and a tooltip title.
    pub title_from_name: bool,
    pub mnemonic: Option<char>,
    pub origin: MenuOrigin,
    pub items: Vec<Gtk3Item>,
}

/// One entry of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gtk3Item {
    /// The accessible name: GTK already strips the mnemonic underscore.
    pub label: String,
    /// From the Action key binding (`<Alt>p`, or `p;<Alt>f:p;` in a GtkMenu).
    pub mnemonic: Option<char>,
    /// The accelerator GTK3 menu items list (third key-binding field), in
    /// GTK syntax (`<Control>n` reads as `<Primary>n`, see `gtk_accel`).
    /// Popover buttons have none.
    pub accel: Option<String>,
    /// ENABLED and SENSITIVE.
    pub enabled: bool,
    pub kind: ItemKind,
    /// Stable for the widget's life; `item_id` turns it into an `n:` id.
    pub node: NodeRef,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemKind {
    /// A plain item: clicking it runs the app's action.
    Action,
    /// `checked` is None where GTK3 does not expose the state: popover
    /// model buttons never carry CHECKED (verified headlessly); GtkCheck-
    /// MenuItem does.
    Check {
        checked: Option<bool>,
    },
    Radio {
        checked: Option<bool>,
    },
    Submenu(Vec<Gtk3Item>),
    Separator,
    /// A section label (not clickable).
    Heading,
}

impl Gtk3Item {
    pub fn id(&self) -> String {
        item_id(&self.node)
    }

    /// Whether `click` may run it (an item, check or radio).
    pub fn clickable(&self) -> bool {
        matches!(
            self.kind,
            ItemKind::Action | ItemKind::Check { .. } | ItemKind::Radio { .. }
        )
    }
}

/// Every item, depth first (submenus after their opener).
pub fn flatten(items: &[Gtk3Item]) -> Vec<&Gtk3Item> {
    let mut out = Vec::new();
    for i in items {
        out.push(i);
        if let ItemKind::Submenu(kids) = &i.kind {
            out.extend(flatten(kids));
        }
    }
    out
}

/// Parses an AT-SPI Action key binding into (mnemonic, accelerator).
/// GTK3 model buttons give `<Alt>p`; menu items give
/// `mnemonic;full-path;accel` such as `n;<Alt>f:n;<Control>n`. The
/// accelerator comes back in the GTK syntax the extension parses (see
/// `gtk_accel`), or None when the field is empty or cannot be read.
pub fn parse_key_binding(binding: &str) -> (Option<char>, Option<String>) {
    let mut fields = binding.split(';');
    let first = fields.next().unwrap_or("");
    let accel = fields.nth(1).and_then(gtk_accel);
    let key = first.rsplit('>').next().unwrap_or("").trim();
    let mut chars = key.chars();
    let mnemonic = match (chars.next(), chars.next()) {
        (Some(c), None) if !c.is_whitespace() => Some(c.to_lowercase().next().unwrap_or(c)),
        _ => None,
    };
    (mnemonic, accel)
}

/// A key binding's accelerator field in GTK syntax: modifiers written
/// `<Primary>`, `<Shift>`, `<Alt>`, `<Super>` in that order, then the
/// keysym name, a single letter lowercased (`<Control><Shift>S` gives
/// `<Primary><Shift>s`). Several accelerators separated by spaces give the
/// first that reads. None for an empty field, an unknown modifier, a
/// missing key or a key that is not a keysym name: a wrong accelerator is
/// worse than none. Same output as the layout table's `canonical`.
pub fn gtk_accel(field: &str) -> Option<String> {
    field.split_whitespace().find_map(one_accel)
}

fn one_accel(token: &str) -> Option<String> {
    let mut mods = [false; 4];
    let mut rest = token;
    while let Some(stripped) = rest.strip_prefix('<') {
        let end = stripped.find('>')?;
        let slot = match stripped[..end].to_ascii_lowercase().as_str() {
            "primary" | "control" | "ctrl" => 0,
            "shift" => 1,
            "alt" | "mod1" => 2,
            "super" | "meta" => 3,
            _ => return None,
        };
        mods[slot] = true;
        rest = &stripped[end + 1..];
    }
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let key = if rest.len() == 1 {
        rest.to_ascii_lowercase()
    } else {
        rest.to_string()
    };
    let names = ["<Primary>", "<Shift>", "<Alt>", "<Super>"];
    let prefix: String = names
        .iter()
        .zip(mods)
        .filter(|(_, on)| *on)
        .map(|(n, _)| *n)
        .collect();
    Some(prefix + &key)
}

/// ENABLED and SENSITIVE (P0.6: both bits; a disabled GTK3 item has neither).
pub fn enabled_bits(bits: u64) -> bool {
    bits & state::ENABLED != 0 && bits & state::SENSITIVE != 0
}
