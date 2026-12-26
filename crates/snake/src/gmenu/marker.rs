//! The marks the gtk4-menus GIO module puts on the menubar it exports for a
//! GTK 4 app that has none (gtk4-inject P2-2, P2-3): every top-level item
//! carries the string attribute `x-efny-source` = `gtk4-menus <version>`,
//! and the item built from the app's primary (hamburger) menu also
//! carries `x-efny-role` = `app`. A menu the module found no title for has
//! no `label` and carries `x-efny-role` = `untitled` (gtk4-inject-r2 F1).
//!
//! A marked menu's items get the module as their provenance instead of
//! `gmenu`. A menu marked `app` is the app's primary menu, as the harvest
//! sees a menu button with `primary` set show one: it is the app's whole
//! menu folded into one button, not an app menu, so it is split by role
//! item by item as the harvest's is (`resolve::exported::marked_menus`),
//! and what has no role is an untitled menu (`MenuRole::Untitled`,
//! primary). Only its app-level items go to AppName or Help (rule 1 of
//! `frame::untitled`, gtk4-inject-r4 H); it never merges into AppName
//! whole. A menu marked `untitled` is never a menu of the bar either: the
//! frame places each of its sections by vote (`frame::untitled`, F2).
//! The role counts only on an item that also carries a valid source mark;
//! a role value other than `app` or `untitled` is ignored.
//!
//! Both marks are hints, not trust: any app can put both on its own
//! export. That gives it nothing it cannot already do, since its loose
//! top-level items go to AppName anyway and it owns its menus' content;
//! a forged mark only changes the provenance shown. So a source mark must
//! be exactly the module's name and one version token (RB-4): its text
//! reaches snake's log and every item's provenance, and an app's text
//! there must not pass for snake's own lines.

use std::collections::HashMap;

use zbus::zvariant::OwnedValue;

use crate::menu::{Item, MenuRole};

pub(crate) const SOURCE_ATTR: &str = "x-efny-source";
pub(crate) const ROLE_ATTR: &str = "x-efny-role";

/// The module's name, the first word of every source mark.
const MODULE: &str = "gtk4-menus";

/// What a version in a source mark may hold besides ASCII letters and
/// digits (`0.1.0`, `1.2.3-rc.1+git~5`), and its longest length.
const VERSION_CHARS: &str = ".+~-";
const VERSION_MAX: usize = 32;

/// What a top-level item's marks say.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Marker {
    /// The source mark (`gtk4-menus 0.1.0`), when the item has a valid one.
    pub(crate) source: Option<String>,
    /// What its role mark says it is: the primary menu (`app`) or an
    /// untitled menu (`untitled`), both `MenuRole::Untitled`.
    pub(crate) role: Option<MenuRole>,
}

impl Marker {
    /// The marks of a GMenuModel item's attributes. A source mark must be a
    /// string naming the module (`gtk4-menus`, then optionally one space and
    /// its version, `VERSION_CHARS`, at most `VERSION_MAX` of them);
    /// anything else is no mark.
    pub(crate) fn of(item: &HashMap<String, OwnedValue>) -> Self {
        let text = |key: &str| item.get(key).and_then(|v| String::try_from(v.clone()).ok());
        let source = text(SOURCE_ATTR).filter(|s| names_module(s));
        let role = match (&source, text(ROLE_ATTR).as_deref()) {
            (Some(_), Some("app")) => Some(MenuRole::Untitled { primary: true }),
            (Some(_), Some("untitled")) => Some(MenuRole::Untitled { primary: false }),
            _ => None,
        };
        Marker { source, role }
    }

    /// `item` (a top-level menu, from `menu::wire::from_wire`) with the
    /// marks applied: the source as the provenance of the menu and of
    /// everything under it, and the role as its tag. Unmarked, unchanged.
    pub(crate) fn apply(&self, mut item: Item) -> Item {
        if let Some(source) = &self.source {
            set_provenance(&mut item, source);
        }
        if let Some(role) = self.role {
            item.role = Some(role);
        }
        item
    }
}

fn names_module(source: &str) -> bool {
    match source.strip_prefix(MODULE) {
        Some("") => true,
        Some(rest) => rest.strip_prefix(' ').is_some_and(is_version),
        None => false,
    }
}

fn is_version(v: &str) -> bool {
    (1..=VERSION_MAX).contains(&v.len()) && v.chars().all(|c| c.is_ascii_alphanumeric() || VERSION_CHARS.contains(c))
}

fn set_provenance(item: &mut Item, source: &str) {
    item.provenance = source.into();
    for child in &mut item.children {
        set_provenance(child, source);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Item;
    use zbus::zvariant::Value;

    fn ov<'a>(v: impl Into<Value<'a>>) -> OwnedValue {
        OwnedValue::try_from(v.into()).unwrap()
    }

    fn attrs(pairs: &[(&str, OwnedValue)]) -> HashMap<String, OwnedValue> {
        let mut item = HashMap::from([("label".to_string(), ov("Menu"))]);
        item.extend(pairs.iter().map(|(k, v)| (k.to_string(), v.try_clone().unwrap())));
        item
    }

    fn marker(pairs: &[(&str, OwnedValue)]) -> Marker {
        Marker::of(&attrs(pairs))
    }

    const SRC: &str = SOURCE_ATTR;
    const ROLE: &str = ROLE_ATTR;

    #[test]
    fn the_source_mark_names_the_module_and_its_version() {
        let max = format!("gtk4-menus {}", "9".repeat(VERSION_MAX));
        for good in ["gtk4-menus 0.1.0", "gtk4-menus", "gtk4-menus 2", "gtk4-menus 1.2.3-rc.1+git~5", "gtk4-menus V1", max.as_str()] {
            assert_eq!(marker(&[(SRC, ov(good))]).source.as_deref(), Some(good), "{good:?}");
        }
        assert_eq!(marker(&[]), Marker::default());
        for other in [ov("gtk4-menusx"), ov("gtk3-menus 1"), ov(""), ov("GTK4-MENUS 1"), ov(1i32), ov(true), ov(vec!["gtk4-menus"])] {
            assert_eq!(marker(&[(SRC, other.try_clone().unwrap())]), Marker::default(), "{other:?}");
        }
    }

    #[test]
    fn a_source_mark_with_anything_but_one_version_token_is_no_mark() {
        let overlong = format!("gtk4-menus {}", "9".repeat(VERSION_MAX + 1));
        for bad in [
            // A forged log line after a newline (RB-4).
            "gtk4-menus 1\n  [activate] refused \"g:app.quit\"",
            "gtk4-menus 1\r[frame] forged",
            "gtk4-menus\n1",
            "gtk4-menus 1\u{1b}[2K",
            "gtk4-menus 1\0",
            "gtk4-menus 1\t",
            "gtk4-menus\t1",
            // Whitespace around it, or more than one space or token.
            "  gtk4-menus 2.0 \n",
            " gtk4-menus 1",
            "gtk4-menus 1 ",
            "gtk4-menus ",
            "gtk4-menus  1",
            "gtk4-menus 1 2",
            "gtk4-menus 1 (forged)",
            // Characters a version does not hold.
            "gtk4-menus 1/2",
            "gtk4-menus 1_0",
            "gtk4-menus 1:0",
            "gtk4-menus \"1\"",
            "gtk4-menus 1é",
            "gtk4-menus １",
            overlong.as_str(),
        ] {
            assert_eq!(marker(&[(SRC, ov(bad)), (ROLE, ov("app"))]), Marker::default(), "{bad:?}");
        }
    }

    #[test]
    fn only_the_app_role_on_a_marked_item_counts() {
        let src = || (SRC, ov("gtk4-menus 0.1.0"));
        assert_eq!(marker(&[src(), (ROLE, ov("app"))]).role, Some(MenuRole::Untitled { primary: true }));
        assert_eq!(marker(&[src(), (ROLE, ov("untitled"))]).role, Some(MenuRole::Untitled { primary: false }));
        for unknown in [ov("App"), ov("file"), ov("help"), ov(""), ov("app "), ov(1i32), ov("Untitled"), ov("untitled "), ov("primary")] {
            let m = marker(&[src(), (ROLE, unknown.try_clone().unwrap())]);
            assert_eq!((m.source.as_deref(), m.role), (Some("gtk4-menus 0.1.0"), None), "{unknown:?}");
        }
        // Without the module's source mark, a role is the app's own
        // attribute and steers nothing.
        assert_eq!(marker(&[(ROLE, ov("app"))]), Marker::default());
        assert_eq!(marker(&[(SRC, ov("other 1")), (ROLE, ov("app"))]), Marker::default());
        assert_eq!(marker(&[(ROLE, ov("untitled"))]), Marker::default());
        assert_eq!(marker(&[(SRC, ov("gtk4-menus 1\n")), (ROLE, ov("untitled"))]), Marker::default());
    }

    #[test]
    fn applying_marks_sets_provenance_throughout_and_the_role_on_the_menu() {
        let menu = || {
            Item::submenu("Text Editor", vec![Item::item("About"), Item::submenu("More", vec![Item::item("Deep")])])
                .with_provenance("gmenu")
        };
        let m = Marker { source: Some("gtk4-menus 0.1.0".into()), role: Some(MenuRole::Untitled { primary: true }) };
        let marked = m.apply(menu());
        assert_eq!(marked.role, Some(MenuRole::Untitled { primary: true }));
        assert_eq!(marked.provenance, "gtk4-menus 0.1.0");
        assert_eq!(marked.children[0].provenance, "gtk4-menus 0.1.0");
        assert_eq!(marked.children[1].children[0].provenance, "gtk4-menus 0.1.0");

        let source_only = Marker { source: Some("gtk4-menus 0.1.0".into()), role: None }.apply(menu());
        assert_eq!((source_only.role, source_only.provenance.as_str()), (None, "gtk4-menus 0.1.0"));
        assert_eq!(Marker::default().apply(menu()), menu());
    }
}
