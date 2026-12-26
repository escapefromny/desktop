use serde::Serialize;

// ---------------------------------------------------------------------------
// JSON types — what we send to the extension
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct MenuItem {
    pub id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub item_type: String, // "item" | "separator" | "submenu" | "builtin"
    pub enabled: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub action: String, // GMenuModel action (e.g. "app.new-tab")
    #[serde(skip_serializing_if = "String::is_empty")]
    pub submenu_id: String, // ID to pass to OpenSubmenu (GMenuModel only)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<MenuItem>, // Pre-fetched children (dbusmenu full tree)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub accel: String, // keyboard accelerator (e.g. "<Primary>c")
    /// The chord the user presses for `accel`, as cabbie maps it for this
    /// app, with Mac glyphs ("⇧⌘Z"). Display only: set only from a
    /// non-empty cabbie chord (`crate::chords`); `accel` is unchanged.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub accel_display: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub url: String, // URL to open (custom configs only)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub exec: String, // shell command to run (custom configs only)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub toggle_type: String, // "" | "checkmark" | "radio"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toggle_state: Option<bool>,
    /// For "builtin" items: what the shell runs ("hide-app", "hide-others":
    /// minimizes every other app's normal windows, R3-4, "show-all",
    /// "quit-app": the App menu's Quit, always this builtin, the app's own
    /// quit item merged into it (R3-3), "window-management", "fullscreen",
    /// "app-extension", "close-window": closes the focused window,
    /// Meta.Window.delete, for an app snake knows no keystroke convention
    /// for, R2-2).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub builtin: String,
    /// Not sent: for an item run by a widget-scoped AT-SPI action, the
    /// keystroke ActivateItem hands back when the action cannot be sent
    /// to the focused widget (findings A1-11). Recorded with the offered
    /// ids (`crate::offered`).
    #[serde(skip)]
    pub fallback_keys: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub(crate) struct MenuResponse {
    pub(crate) app_name: String,
    pub(crate) items: Vec<MenuItem>,
    // No `source_empty` (the extension's retry ask): since an export with
    // no items is no export (gtk4-inject-r3 G2, RB3-1), snake never asks.
    // Its watch tells the extension when the export fills.
}

impl MenuResponse {
    pub(crate) fn empty() -> Self {
        Self::default()
    }

    pub(crate) fn of(items: Vec<MenuItem>) -> Self {
        Self { items, ..Self::default() }
    }

    pub(crate) fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| r#"{"app_name":"","items":[]}"#.into())
    }
}

/// Normalize an app ID or wm_class into a display name.
/// "dev.warp.Warp" → "Warp", "org.Nemo" → "Nemo", "nemo" → "Nemo"
pub(crate) fn normalize_app_name(app_id: &str) -> String {
    // Take the last segment after dots
    let name = app_id.rsplit('.').next().unwrap_or(app_id);

    // Title-case: uppercase first char, keep the rest as-is
    let mut chars = name.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().to_string() + chars.as_str(),
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Strip mnemonic underscores from labels: "_File" → "File", "New _Tab" → "New Tab"
pub(crate) fn strip_mnemonic(label: &str) -> String {
    let mut result = String::with_capacity(label.len());
    let mut chars = label.chars();
    while let Some(c) = chars.next() {
        if c == '_' {
            // The next char is the mnemonic — include it without the underscore
            if let Some(next) = chars.next() {
                result.push(next);
            }
        } else {
            result.push(c);
        }
    }
    result
}
