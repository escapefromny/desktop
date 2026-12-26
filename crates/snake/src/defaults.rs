use crate::model::MenuItem;

/// Build default menus for apps with no exported menus.
/// Items have accel fields so the extension can fire keybindings directly.
pub(crate) fn build_default_menus() -> Vec<MenuItem> {
    fn item(label: &str, accel: &str) -> MenuItem {
        MenuItem {
            fallback_keys: String::new(),
            accel_display: String::new(),
            id: String::new(),
            label: label.into(),
            item_type: "item".into(),
            enabled: true,
            action: String::new(),
            submenu_id: String::new(),
            children: vec![],
            accel: accel.into(),
            url: String::new(),
            exec: String::new(),
            toggle_type: String::new(),
            toggle_state: None,
            builtin: String::new(),
        }
    }

    fn separator() -> MenuItem {
        MenuItem {
            fallback_keys: String::new(),
            accel_display: String::new(),
            id: String::new(),
            label: String::new(),
            item_type: "separator".into(),
            enabled: false,
            action: String::new(),
            submenu_id: String::new(),
            children: vec![],
            accel: String::new(),
            url: String::new(),
            exec: String::new(),
            toggle_type: String::new(),
            toggle_state: None,
            builtin: String::new(),
        }
    }

    fn submenu(label: &str, children: Vec<MenuItem>) -> MenuItem {
        MenuItem {
            fallback_keys: String::new(),
            accel_display: String::new(),
            id: String::new(),
            label: label.into(),
            item_type: "submenu".into(),
            enabled: true,
            action: String::new(),
            submenu_id: String::new(),
            children,
            accel: String::new(),
            url: String::new(),
            exec: String::new(),
            toggle_type: String::new(),
            toggle_state: None,
            builtin: String::new(),
        }
    }

    vec![
        submenu("File", vec![
            item("New", "<Primary>n"),
            item("Open", "<Primary>o"),
            separator(),
            item("Save", "<Primary>s"),
            item("Save As", "<Primary><Shift>s"),
            separator(),
            item("Close", "<Primary>w"),
        ]),
        submenu("Edit", vec![
            item("Undo", "<Primary>z"),
            item("Redo", "<Primary><Shift>z"),
            separator(),
            item("Cut", "<Primary>x"),
            item("Copy", "<Primary>c"),
            item("Paste", "<Primary>v"),
            separator(),
            item("Select All", "<Primary>a"),
            item("Find", "<Primary>f"),
        ]),
        submenu("View", vec![
            item("Zoom In", "<Primary>plus"),
            item("Zoom Out", "<Primary>minus"),
            item("Reset Zoom", "<Primary>0"),
            separator(),
            item("Fullscreen", "F11"),
        ]),
    ]
}
