//! Draft types the harvester produces. They mirror GtkBuilder's `<menu>`
//! model closely and carry provenance, so menu resolution (M1) can convert
//! them into the internal menu model without consulting the files again.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// What identifies an app binary for caching: a draft is reused only while
/// all of these are unchanged.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BinaryIdentity {
    pub path: PathBuf,
    pub mtime_secs: i64,
    pub mtime_nanos: i64,
    pub size: u64,
    /// Hex of the ELF `NT_GNU_BUILD_ID` note, when the binary has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_id: Option<String>,
}

/// Where a `.ui` document came from.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ResourceOrigin {
    /// A GResource bundle in an ELF section (`.gresource.*`).
    ElfSection { section: String, resource: String },
    /// A GResource bundle embedded at a byte offset without a section.
    EmbeddedBlob { offset: u64, resource: String },
    /// A separate `.gresource` file the binary names or ships beside it.
    ExternalFile { resource: String },
    /// GtkBuilder XML stored as a plain string (gtk-rs templates).
    Inline { offset: u64 },
}

/// Provenance of a harvested menu or shortcut.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Provenance {
    /// The file holding the resource: the app binary, one of its private
    /// libraries, or an external `.gresource` file.
    pub file: PathBuf,
    pub origin: ResourceOrigin,
}

impl Provenance {
    /// A short human-readable location, e.g. `/usr/bin/x .gresource.x:/a/b.ui`.
    pub fn describe(&self) -> String {
        let f = self.file.display();
        match &self.origin {
            ResourceOrigin::ElfSection { section, resource } => format!("{f} [{section}] {resource}"),
            ResourceOrigin::EmbeddedBlob { offset, resource } => format!("{f} [blob@{offset:#x}] {resource}"),
            ResourceOrigin::ExternalFile { resource } => format!("{f} {resource}"),
            ResourceOrigin::Inline { offset } => format!("{f} [inline@{offset:#x}]"),
        }
    }

    /// The resource path of a document read from a bundle; None inline.
    pub fn resource(&self) -> Option<&str> {
        match &self.origin {
            ResourceOrigin::ElfSection { resource, .. }
            | ResourceOrigin::EmbeddedBlob { resource, .. }
            | ResourceOrigin::ExternalFile { resource } => Some(resource),
            ResourceOrigin::Inline { .. } => None,
        }
    }
}

/// A translatable string as written in the `.ui` (the English msgid).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct Label {
    pub text: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub translatable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
}

/// A target value for a parameterized action. With `variant_type` set, the
/// value is GVariant text; without it, the value is a plain string.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_type: Option<String>,
}

/// How an item's accelerator was found (`crate::accels`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum AccelFrom {
    /// The item's own `accel` attribute in the menu.
    MenuAttribute,
    /// A shortcuts-dialog item whose `action-name` equals the item's action.
    ShortcutAction,
    /// A shortcuts-dialog item whose normalized title equals the label.
    ShortcutTitle,
    /// The accelerator table for the binary's build-id (configs `accels/`).
    Table,
    /// A `GtkShortcut` binding in a controller of the main window's tree.
    GtkShortcut,
    /// The toolkit's own key: AdwApplication binds `app.shortcuts` to
    /// `<Primary>question` when the app ships its shortcuts dialog.
    Toolkit,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct MenuItemDraft {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Label>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accel_from: Option<AccelFrom>,
    /// The title of the shortcuts-dialog item this item was matched to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut_title: Option<String>,
    /// `custom` items name a widget slot (no action of their own).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden_when: Option<String>,
    /// Other attributes (`id`, `icon`, `verb-icon`, ...), in document order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<(String, String)>,
}

/// One entry of a menu, section or submenu.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum MenuEntry {
    Item(MenuItemDraft),
    Section(MenuGroup),
    Submenu(MenuGroup),
}

/// A section or submenu: an optional label and its entries.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct MenuGroup {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Label>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_hint: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<(String, String)>,
    pub entries: Vec<MenuEntry>,
}

/// One `<menu id="...">` from the app's own `.ui`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct MenuDraft {
    pub id: String,
    pub provenance: Provenance,
    pub entries: Vec<MenuEntry>,
    /// The app shows this menu from a menu bar, or from a menu button in
    /// a header or action bar (`attach`): one of its own menus, not a
    /// context menu.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shown_in_bar: bool,
    /// A menu button with `primary` set shows it (`attach`): the app's
    /// primary (hamburger) menu.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub primary: bool,
}

/// One item of a shortcuts dialog (AdwShortcutsItem / GtkShortcutsShortcut).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ShortcutDraft {
    pub title: Label,
    /// Section (Adw) or group (Gtk) title, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accelerator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_name: Option<String>,
    pub provenance: Provenance,
}

/// One `GtkShortcut` of a `GtkShortcutController` whose action is an
/// action (`action(win.foo)`), with where its controller sits.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BindingDraft {
    /// The `trigger` as written (`<Ctrl>F|slash`).
    pub trigger: String,
    pub action: String,
    /// The `arguments` as plain text: a GVariant string unquoted, any
    /// other value as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// The controller belongs to the main window's tree, not a dialog,
    /// another window or a popover (`bindings`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub eligible: bool,
    pub provenance: Provenance,
}

/// What the toolkit itself binds, from the app's linkage and resources.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct ToolkitDraft {
    /// The binary links libadwaita (`DT_NEEDED libadwaita-1.so.*`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub libadwaita: bool,
    /// The binary links GTK 3 (`DT_NEEDED libgtk-3.so.*`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gtk3: bool,
    /// The binary links GTK 4 (`DT_NEEDED libgtk-4.so.*`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gtk4: bool,
    /// Resource directories holding a `shortcuts-dialog.ui` whose root is
    /// an `AdwShortcutsDialog` (`/org/gnome/nautilus`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shortcuts_dialogs: Vec<String>,
}

impl ToolkitDraft {
    /// Whether the binary links GTK 4 and not GTK 3: its windows have no
    /// GTK 3 menus to read (R4-3). A binary that links both, or neither
    /// itself (GTK only through a private library, or not at all), is not.
    pub fn gtk4_only(&self) -> bool {
        self.gtk4 && !self.gtk3
    }
}

/// Everything harvested for one app binary.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AppDraft {
    pub identity: BinaryIdentity,
    /// Other files whose content went into the draft (private libraries,
    /// external bundles); a change to any of them invalidates the cache.
    #[serde(default)]
    pub dependencies: Vec<BinaryIdentity>,
    pub menus: Vec<MenuDraft>,
    pub shortcuts: Vec<ShortcutDraft>,
    /// `GtkShortcut` bindings to actions, from every controller.
    #[serde(default)]
    pub bindings: Vec<BindingDraft>,
    #[serde(default)]
    pub toolkit: ToolkitDraft,
    /// Every resource bundle or document that was read, for debugging.
    pub sources: Vec<Provenance>,
    /// Problems that did not stop the harvest (corrupt entry, bad XML...).
    pub warnings: Vec<String>,
}
