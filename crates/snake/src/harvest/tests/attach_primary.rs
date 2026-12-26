//! Which menus a primary menu button shows (`harvest::attach`, gtk4-inject-r2
//! F2): `GtkMenuButton:primary` set true, the menu-model given directly or
//! through its inline `GtkPopoverMenu`, wherever the button sits.

use crate::harvest::attach::{mark, scan};
use crate::harvest::model::{MenuDraft, Provenance, ResourceOrigin};
use crate::harvest::xml;

fn prov(resource: &str) -> Provenance {
    Provenance {
        file: "/usr/bin/x".into(),
        origin: ResourceOrigin::ExternalFile {
            resource: resource.into(),
        },
    }
}

/// The ids of `menus` (resource, id) marked primary, given `docs`.
fn primary(docs: &[(&str, &str)], menus: &[(&str, &str)]) -> Vec<String> {
    let refs: Vec<_> = docs
        .iter()
        .map(|(r, body)| {
            (
                prov(r),
                scan(&xml::parse(&format!("<interface>{body}</interface>")).unwrap()),
            )
        })
        .collect();
    let mut drafts: Vec<MenuDraft> = menus
        .iter()
        .map(|(r, id)| MenuDraft {
            id: id.to_string(),
            provenance: prov(r),
            entries: vec![],
            shown_in_bar: false,
            primary: false,
        })
        .collect();
    mark(&mut drafts, &refs);
    drafts
        .into_iter()
        .filter(|m| m.primary)
        .map(|m| m.id)
        .collect()
}

fn one(body: &str) -> Vec<String> {
    primary(&[("/a.ui", body)], &[("/a.ui", "m")])
}

fn button(class: &str, props: &str) -> String {
    format!("<object class=\"AdwHeaderBar\"><child><object class=\"{class}\">{props}</object></child></object>")
}

const YES: &[&str] = &["m"];
const NO: &[&str] = &[];

#[test]
fn a_menu_button_with_primary_set_in_any_spelling() {
    for value in ["true", "True", "TRUE", "yes", "1", "t", "y", " true "] {
        let body = button("GtkMenuButton", &format!("<property name=\"menu-model\">m</property><property name=\"primary\">{value}</property>"));
        assert_eq!(one(&body), YES, "{value:?}");
    }
    // The property order does not matter, nor the old spelling of the model.
    let body = button(
        "GtkMenuButton",
        "<property name=\"primary\">true</property><property name=\"menu_model\"> m </property>",
    );
    assert_eq!(one(&body), YES);
}

#[test]
fn primary_false_or_absent_is_no_mark() {
    for value in ["false", "False", "no", "0", "", "maybe"] {
        let body = button("GtkMenuButton", &format!("<property name=\"menu-model\">m</property><property name=\"primary\">{value}</property>"));
        assert_eq!(one(&body), NO, "{value:?}");
    }
    // Papers' "Document Menu" button: in a header bar, not primary.
    assert_eq!(
        one(&button(
            "GtkMenuButton",
            "<property name=\"menu-model\">m</property>"
        )),
        NO
    );
}

#[test]
fn through_the_buttons_popover_menu() {
    let body = button(
        "GtkMenuButton",
        "<property name=\"primary\">true</property><property name=\"popover\"><object class=\"GtkPopoverMenu\"><property name=\"menu-model\">m</property></object></property>",
    );
    assert_eq!(one(&body), YES);
    // A plain popover is not a menu.
    let body = button(
        "GtkMenuButton",
        "<property name=\"primary\">true</property><property name=\"popover\"><object class=\"GtkPopover\"><property name=\"menu-model\">m</property></object></property>",
    );
    assert_eq!(one(&body), NO);
}

#[test]
fn wherever_the_button_sits_but_only_on_a_menu_button() {
    // Outside any bar (a sidebar's own box), still the primary menu.
    let body = "<object class=\"GtkBox\"><child><object class=\"GtkMenuButton\"><property name=\"menu-model\">m</property><property name=\"primary\">true</property></object></child></object>";
    assert_eq!(one(body), YES);
    // `primary` on another widget, or a nested child's property, is not the button's.
    let other = "<object class=\"GtkToggleButton\"><property name=\"menu-model\">m</property><property name=\"primary\">true</property></object>";
    assert_eq!(one(other), NO);
    let nested = button("GtkMenuButton", "<property name=\"menu-model\">m</property><child><object class=\"GtkLabel\"><property name=\"primary\">true</property></object></child>");
    assert_eq!(one(&nested), NO);
}

#[test]
fn matched_within_its_own_document_and_never_for_an_unnamed_menu() {
    let body = button(
        "GtkMenuButton",
        "<property name=\"menu-model\">m</property><property name=\"primary\">true</property>",
    );
    // The same id in another document is another menu.
    assert_eq!(primary(&[("/a.ui", &body)], &[("/b.ui", "m")]), NO);
    assert_eq!(
        primary(&[("/a.ui", &body)], &[("/a.ui", "m"), ("/b.ui", "m")]),
        YES
    );
    assert_eq!(primary(&[("/a.ui", &body)], &[("/a.ui", "")]), NO);
}

#[test]
fn the_draft_carries_the_mark_and_older_drafts_read_as_unmarked() {
    let draft = MenuDraft {
        id: "m".into(),
        provenance: prov("/a.ui"),
        entries: vec![],
        shown_in_bar: true,
        primary: true,
    };
    let json = serde_json::to_string(&draft).unwrap();
    assert!(json.contains("\"primary\":true"), "{json}");
    assert_eq!(serde_json::from_str::<MenuDraft>(&json).unwrap(), draft);
    let plain = MenuDraft {
        primary: false,
        ..draft
    };
    let json = serde_json::to_string(&plain).unwrap();
    assert!(!json.contains("primary"), "{json}");
    assert_eq!(serde_json::from_str::<MenuDraft>(&json).unwrap(), plain);
}
