use super::*;
use crate::glib::Variant;
use crate::model::Item;

fn item(label: &str, action: Option<&str>, links: Vec<(&str, Menu)>) -> Item {
    let mut attrs = vec![("label".to_string(), Variant::string(label))];
    if let Some(a) = action {
        attrs.insert(0, ("action".to_string(), Variant::string(a)));
    }
    Item {
        attrs,
        links: links.into_iter().map(|(n, m)| (n.to_string(), m)).collect(),
    }
}

#[test]
fn labels_map_to_actions_through_sections_and_submenus() {
    let sub = Menu {
        items: vec![item("Zoom In", Some("page.zoom-in"), vec![])],
    };
    let section = Menu {
        items: vec![item(
            "Case Sensitive",
            Some("search-options.case-sensitive"),
            vec![],
        )],
    };
    let m = Menu {
        items: vec![
            item("_About", Some("app.about"), vec![]),
            item("", None, vec![("section", section)]),
            item("View", None, vec![("submenu", sub)]),
        ],
    };
    let got = label_actions(&m);
    assert_eq!(got.len(), 3);
    assert_eq!(got["About"], "app.about");
    assert_eq!(got["Case Sensitive"], "search-options.case-sensitive");
    assert_eq!(got["Zoom In"], "page.zoom-in");
}

#[test]
fn mnemonics_are_stripped() {
    assert_eq!(strip_mnemonic("_Case Sensitive"), "Case Sensitive");
    assert_eq!(
        strip_mnemonic("Re_gular Expressions"),
        "Regular Expressions"
    );
    assert_eq!(strip_mnemonic("Save _As…"), "Save As…");
    assert_eq!(strip_mnemonic("a__b"), "a_b");
    assert_eq!(strip_mnemonic("trailing_"), "trailing_");
    assert_eq!(strip_mnemonic(""), "");
    assert_eq!(strip_mnemonic("none"), "none");
}

#[test]
fn labels_that_differ_only_by_mnemonic_are_one_label() {
    let m = Menu {
        items: vec![
            item("_Copy", Some("a.copy"), vec![]),
            item("C_opy", Some("b.copy"), vec![]),
        ],
    };
    assert!(label_actions(&m).is_empty());
}

#[test]
fn a_label_shared_by_two_actions_is_dropped_by_one_action_kept() {
    let m = Menu {
        items: vec![
            item("Copy", Some("a.copy"), vec![]),
            item("Copy", Some("b.copy"), vec![]),
            item("Paste", Some("a.paste"), vec![]),
            item("Paste", Some("a.paste"), vec![]),
        ],
    };
    let got = label_actions(&m);
    assert_eq!(got.len(), 1);
    assert_eq!(got["Paste"], "a.paste");
    assert!(label_actions(&Menu::default()).is_empty());
}

fn button(widget: usize, enabled: bool) -> Button {
    Button {
        widget: std::ptr::without_provenance_mut(widget),
        enabled,
        toggle: None,
    }
}

#[test]
fn a_button_is_found_by_its_owner_then_by_the_action_alone() {
    let (a, b, c) = (
        std::ptr::without_provenance_mut::<std::ffi::c_void>(0x10),
        std::ptr::without_provenance_mut(0x20),
        std::ptr::without_provenance_mut(0x30),
    );
    let mut bs = Buttons::default();
    bs.by_owner
        .insert((a as usize, "x.copy".into()), button(1, true));
    bs.by_owner
        .insert((b as usize, "x.copy".into()), button(2, false));
    bs.any.insert("x.copy".into(), button(3, true));
    bs.any.insert("x.paste".into(), button(4, true));
    let widget = |o, act| bs.get(o, act).map(|b| b.widget as usize);
    // Two owners of the same menu: each its own button.
    assert_eq!(widget(a, "x.copy"), Some(1));
    assert_eq!(widget(b, "x.copy"), Some(2));
    assert!(!bs.get(b, "x.copy").unwrap().enabled);
    // An owner with no popover button of its own: the window's widget.
    assert_eq!(widget(c, "x.copy"), Some(3));
    assert_eq!(widget(a, "x.paste"), Some(4));
    assert_eq!(widget(a, "x.cut"), None);
    assert!(Buttons::default().get(a, "x.copy").is_none());
}
