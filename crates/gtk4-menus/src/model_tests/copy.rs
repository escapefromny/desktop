use super::*;

#[test]
fn read_captures_items_attributes_and_links() {
    let mut models = Vec::new();
    let m = fixture(false);
    let s = unsafe { read(m.ptr(), &mut models) };
    assert_eq!(s.items.len(), 4);
    assert_eq!(label(&s.items[0]).as_deref(), Some("_About"));
    assert_eq!(
        s.items[0].attr("action").and_then(Variant::str).as_deref(),
        Some("app.about")
    );
    let names: Vec<&str> = s.items[1].links.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["section"]);
    let section = &s.items[1].links[0].1;
    assert_eq!(section.items.len(), 3);
    assert_eq!(
        section.items[2]
            .attr("target")
            .map(Variant::type_string)
            .as_deref(),
        Some("s")
    );
    assert_eq!(s.items[2].links[0].0, "submenu");
    // Attributes come sorted by name.
    let attrs: Vec<&str> = section.items[1]
        .attrs
        .iter()
        .map(|(n, _)| n.as_str())
        .collect();
    assert_eq!(attrs, ["action", "label", "target"]);
    assert_eq!(models.len(), 3, "top, section, submenu");
    assert_eq!(s.action_count(), 5);
    assert!(!s.is_empty());
    assert!(snap(&menu()).is_empty());
}

#[test]
fn structurally_identical_models_compare_equal() {
    let (a, b) = (fixture(false), fixture(true));
    assert_ne!(a.ptr(), b.ptr());
    assert_eq!(snap(&a), snap(&b));
}

#[test]
fn any_difference_makes_models_unequal() {
    let base = snap(&fixture(false));
    let other = |f: &dyn Fn(&Obj)| {
        let m = fixture(false);
        f(&m);
        snap(&m)
    };
    assert_ne!(base, other(&|m| append(m, &item(Some("Extra"), None))));
    // Same label, other action.
    let mut changed = base.clone();
    changed.items[0].attrs[0].1 = Variant::string("app.quit");
    assert_ne!(base, changed);
    // Same value, other type: "1" vs 1.
    let (x, y) = (menu(), menu());
    let (ix, iy) = (
        item(Some("a"), Some("win.n")),
        item(Some("a"), Some("win.n")),
    );
    set(&ix, "target", &Variant::string("1"));
    set(&iy, "target", &int32(1));
    append(&x, &ix);
    append(&y, &iy);
    assert_ne!(snap(&x), snap(&y));
}

#[test]
fn build_copies_and_rewrites_actions() {
    let src = snap(&fixture(false));
    let mut seen = Vec::new();
    let copy = build(&src, &mut |a, t| {
        seen.push((a.to_string(), t.map(str::to_string)));
        if a == "page.zoom-in" {
            None
        } else {
            Some(format!("x.{a}"))
        }
    });
    let out = snap(&copy);
    assert_eq!(out.items.len(), 3, "the custom item is left out");
    assert_eq!(
        out.items[0]
            .attr("action")
            .and_then(Variant::str)
            .as_deref(),
        Some("x.app.about")
    );
    let section = &out.items[1].links[0].1;
    assert_eq!(
        section.items[1]
            .attr("action")
            .and_then(Variant::str)
            .as_deref(),
        Some("x.win.mode")
    );
    assert_eq!(
        section.items[1].attr("target"),
        Some(&Variant::string("basic"))
    );
    let zoom = &out.items[2].links[0].1.items[0];
    assert_eq!(label(zoom).as_deref(), Some("Zoom In"));
    assert!(
        zoom.attr("action").is_none(),
        "None drops the action, keeps the item"
    );
    assert_eq!(
        seen.iter()
            .filter(|(_, t)| t.as_deref() == Some("s"))
            .count(),
        2,
        "radio targets typed"
    );
    assert!(seen.contains(&("search-options.case-sensitive".to_string(), None)));
}

#[test]
fn an_identity_copy_equals_the_source_minus_custom_items() {
    let src = snap(&fixture(false));
    let copy = snap(&build(&src, &mut |a, _| Some(a.to_string())));
    let mut expect = src.clone();
    expect.items.retain(|i| i.attr("custom").is_none());
    assert_eq!(copy, expect);
}

#[test]
fn a_model_of_custom_items_only_is_not_copyable() {
    let m = menu();
    let custom = item(None, None);
    set(&custom, "custom", &Variant::string("zoom"));
    append(&m, &custom);
    assert!(!snap(&m).is_empty());
    assert!(!snap(&m).copyable());
    assert!(!snap(&menu()).copyable());
    assert!(snap(&fixture(false)).copyable());
}
