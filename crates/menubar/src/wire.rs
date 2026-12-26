//! snake's JSON: the replies to FocusChanged and OpenSubmenu.
use serde::Deserialize;

/// The AppName menu, always the first item of a FocusChanged reply.
pub const APP_MENU: &str = "k:app";

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Reply {
    pub app_name: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Separator,
    Submenu,
    Builtin,
    /// Also anything a later snake adds.
    #[default]
    #[serde(other)]
    Item,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Item {
    pub id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub enabled: bool,
    pub action: String,
    pub submenu_id: String,
    pub children: Vec<Item>,
    /// A GTK accelerator, or display text from a dbusmenu app.
    pub accel: String,
    /// cabbie's chord for it in Mac glyphs, shown instead when there is one.
    pub accel_display: String,
    pub url: String,
    pub exec: String,
    pub toggle_type: String,
    pub toggle_state: bool,
    pub builtin: String,
}

pub fn parse(json: &str) -> Result<Reply, serde_json::Error> {
    serde_json::from_str(json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_snake_leaves_out_as_empty() {
        let r = parse(
            r#"{"app_name":"Files","items":[
                {"id":"k:app","label":"Files","type":"submenu","enabled":true,"submenu_id":"k:app"},
                {"id":"x","label":"Wrap","type":"item","enabled":false,"toggle_type":"checkmark","toggle_state":true},
                {"id":"","label":"","type":"separator","enabled":true},
                {"id":"q","label":"Quit","type":"builtin","enabled":true,"builtin":"quit-app"},
                {"id":"n","label":"New","type":"something-new","enabled":true}]}"#,
        )
        .unwrap();
        assert_eq!(r.app_name, "Files");
        assert_eq!((r.items[0].kind, r.items[0].submenu_id.as_str()), (Kind::Submenu, APP_MENU));
        assert!(r.items[1].toggle_state && !r.items[1].enabled && r.items[1].action.is_empty());
        assert_eq!(r.items[2].kind, Kind::Separator);
        assert_eq!((r.items[3].kind, r.items[3].builtin.as_str()), (Kind::Builtin, "quit-app"));
        assert_eq!(r.items[4].kind, Kind::Item);
        assert!(parse("nonsense").is_err());
    }
}
