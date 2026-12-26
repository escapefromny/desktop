//! Which menus a bar shows (`harvest::attach`), from the `.ui` alone.

use crate::harvest::attach::{mark, scan, MAX_TEMPLATE_NESTING};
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

/// Which of `ids` (each a menu of document `menus_in`) are marked, given
/// `docs` (resource, `<interface>` body).
fn shown(docs: &[(&str, &str)], menus: &[(&str, &str)]) -> Vec<String> {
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
        .filter(|m| m.shown_in_bar)
        .map(|m| m.id)
        .collect()
}

fn one(body: &str) -> Vec<String> {
    shown(&[("/a.ui", body)], &[("/a.ui", "m")])
}

const YES: &[&str] = &["m"];
const NO: &[&str] = &[];

#[test]
fn a_menu_button_in_a_header_bar() {
    for bar in ["AdwHeaderBar", "GtkHeaderBar", "GtkActionBar"] {
        let body = format!("<object class=\"{bar}\"><child><object class=\"GtkMenuButton\"><property name=\"menu-model\">m</property></object></child></object>");
        assert_eq!(one(&body), YES, "{bar}");
    }
    // Deeper inside the bar, the old spelling, and surrounding blanks.
    let body = "<object class=\"AdwHeaderBar\"><child><object class=\"GtkBox\"><child><object class=\"GtkMenuButton\"><property name=\"menu_model\"> m </property></object></child></object></child></object>";
    assert_eq!(one(body), YES);
}

#[test]
fn a_split_button_directly_or_through_its_popover_menu() {
    let direct = "<object class=\"AdwHeaderBar\"><child><object class=\"AdwSplitButton\"><property name=\"menu-model\">m</property></object></child></object>";
    assert_eq!(one(direct), YES);
    let popover = "<object class=\"AdwHeaderBar\"><child><object class=\"AdwSplitButton\"><property name=\"popover\"><object class=\"GtkPopoverMenu\"><property name=\"menu-model\">m</property></object></property></object></child></object>";
    assert_eq!(one(popover), YES);
}

#[test]
fn a_menu_bar_anywhere() {
    assert_eq!(one("<object class=\"GtkBox\"><child><object class=\"GtkPopoverMenuBar\"><property name=\"menu-model\">m</property></object></child></object>"), YES);
}

#[test]
fn context_and_row_menus_are_not_shown_from_a_bar() {
    // AdwTabView's tab menu (right click).
    assert_eq!(one("<object class=\"AdwHeaderBar\"><child><object class=\"AdwTabView\"><property name=\"menu-model\">m</property></object></child></object>"), NO);
    // A popover menu no button holds (Loupe's image menu).
    assert_eq!(one("<object class=\"AdwHeaderBar\"><child><object class=\"GtkPopoverMenu\"><property name=\"menu-model\">m</property></object></child></object>"), NO);
    // A popover menu inside a non-button.
    assert_eq!(one("<object class=\"AdwHeaderBar\"><child><object class=\"GtkButton\"><property name=\"popover\"><object class=\"GtkPopoverMenu\"><property name=\"menu-model\">m</property></object></property></object></child></object>"), NO);
    // A menu button in a list row (Settings' input rows) or a search bar.
    assert_eq!(one("<object class=\"AdwActionRow\"><child><object class=\"GtkMenuButton\"><property name=\"menu-model\">m</property></object></child></object>"), NO);
    assert_eq!(one("<object class=\"GtkSearchBar\"><child><object class=\"GtkMenuButton\"><property name=\"menu-model\">m</property></object></child></object>"), NO);
    // Nothing attaches it, or an empty model.
    assert_eq!(one("<object class=\"AdwHeaderBar\"/>"), NO);
    assert_eq!(one("<object class=\"AdwHeaderBar\"><child><object class=\"GtkMenuButton\"><property name=\"menu-model\"> </property></object></child></object>"), NO);
}

#[test]
fn a_template_whose_parent_is_a_bar() {
    let body = "<template class=\"MyBar\" parent=\"AdwHeaderBar\"><child><object class=\"GtkMenuButton\"><property name=\"menu-model\">m</property></object></child></template>";
    assert_eq!(one(body), YES);
}

/// A document defining template `class` (in `parent`) whose only content
/// is `inner`.
fn template(class: &str, inner: &str) -> String {
    format!("<template class=\"{class}\" parent=\"AdwBin\"><child>{inner}</child></template>")
}

const BUTTON: &str =
    "<object class=\"GtkMenuButton\"><property name=\"menu-model\">m</property></object>";

#[test]
fn a_template_a_bar_holds_in_another_document() {
    // Nautilus: the view controls' button, its template in the header bar.
    let controls = template("ViewControls", BUTTON);
    let toolbar = template(
        "Toolbar",
        "<object class=\"AdwHeaderBar\"><child><object class=\"ViewControls\"/></child></object>",
    );
    assert_eq!(
        shown(
            &[("/c.ui", &controls), ("/t.ui", &toolbar)],
            &[("/c.ui", "m")]
        ),
        YES
    );
    // Placed only outside bars: not shown from one.
    let sidebar = template(
        "Sidebar",
        "<object class=\"GtkBox\"><child><object class=\"ViewControls\"/></child></object>",
    );
    assert_eq!(
        shown(
            &[("/c.ui", &controls), ("/s.ui", &sidebar)],
            &[("/c.ui", "m")]
        ),
        NO
    );
    // Never placed at all.
    assert_eq!(shown(&[("/c.ui", &controls)], &[("/c.ui", "m")]), NO);
}

#[test]
fn template_nesting_is_followed_to_its_bound() {
    // T0 holds the button; Ti sits in T(i+1); the last sits in a header
    // bar. Each document is a template.
    let chain = |levels: usize| {
        let mut docs = vec![("/t0.ui".to_string(), template("T0", BUTTON))];
        for i in 1..=levels {
            docs.push((
                format!("/t{i}.ui"),
                template(&format!("T{i}"), &format!("<object class=\"T{}\"/>", i - 1)),
            ));
        }
        docs.push(("/bar.ui".into(), template("Top", &format!("<object class=\"AdwHeaderBar\"><child><object class=\"T{levels}\"/></child></object>"))));
        docs
    };
    let run = |docs: Vec<(String, String)>| {
        let docs: Vec<(&str, &str)> = docs.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        shown(&docs, &[("/t0.ui", "m")])
    };
    assert_eq!(run(chain(MAX_TEMPLATE_NESTING)), YES);
    assert_eq!(run(chain(MAX_TEMPLATE_NESTING + 1)), NO);
}

#[test]
fn a_use_names_a_menu_of_its_own_document_only() {
    let bar = format!("<object class=\"AdwHeaderBar\"><child>{BUTTON}</child></object>");
    // Same id in another document: not the one the button shows.
    assert_eq!(
        shown(&[("/a.ui", &bar), ("/b.ui", "")], &[("/b.ui", "m")]),
        NO
    );
    assert_eq!(
        shown(
            &[("/a.ui", &bar), ("/b.ui", "")],
            &[("/a.ui", "m"), ("/b.ui", "m")]
        ),
        YES
    );
    // A menu with no id is never named.
    assert_eq!(shown(&[("/a.ui", &bar)], &[("/a.ui", "")]), NO);
}

#[test]
fn the_draft_carries_the_mark_and_the_cache_keeps_it() {
    let draft = MenuDraft {
        id: "m".into(),
        provenance: prov("/a.ui"),
        entries: vec![],
        shown_in_bar: true,
        primary: false,
    };
    let json = serde_json::to_string(&draft).unwrap();
    assert!(json.contains("\"shown_in_bar\":true"), "{json}");
    assert_eq!(serde_json::from_str::<MenuDraft>(&json).unwrap(), draft);
    // Unmarked menus write nothing, and older drafts read as unmarked.
    let plain = MenuDraft {
        shown_in_bar: false,
        ..draft
    };
    let json = serde_json::to_string(&plain).unwrap();
    assert!(!json.contains("shown_in_bar"), "{json}");
    assert_eq!(serde_json::from_str::<MenuDraft>(&json).unwrap(), plain);
}
