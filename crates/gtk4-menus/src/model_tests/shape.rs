use super::*;

#[test]
fn a_cyclic_model_is_cut_and_a_shared_one_is_read_twice() {
    let m = menu();
    let it = item(Some("Loop"), None);
    link(&it, "submenu", &m);
    append(&m, &it);
    let mut models = Vec::new();
    let s = unsafe { read(m.ptr(), &mut models) };
    assert_eq!(models.len(), 1);
    assert_eq!(s.items.len(), 1);
    assert!(
        s.items[0].links[0].1.is_empty(),
        "the link back to an ancestor is cut"
    );

    let shared = menu();
    append(&shared, &item(Some("Shared"), Some("app.x")));
    let top = menu();
    for l in ["A", "B"] {
        let it = item(Some(l), None);
        link(&it, "section", &shared);
        append(&top, &it);
    }
    let mut models = Vec::new();
    let s = unsafe { read(top.ptr(), &mut models) };
    assert_eq!(models.len(), 2);
    assert_eq!(s.items[0].links[0].1, s.items[1].links[0].1);
    assert_eq!(s.items[1].links[0].1.items.len(), 1);
}

#[test]
fn depth_is_bounded() {
    let mut inner = menu();
    append(&inner, &item(Some("leaf"), None));
    for _ in 0..(MAX_DEPTH + 4) {
        let outer = menu();
        let it = item(Some("level"), None);
        link(&it, "submenu", &inner);
        append(&outer, &it);
        inner = outer;
    }
    let mut depth = 0;
    let mut cur = snap(&inner);
    while let Some(next) = cur
        .items
        .first()
        .and_then(|i| i.links.first())
        .map(|(_, m)| m.clone())
    {
        depth += 1;
        cur = next;
    }
    assert_eq!(depth, MAX_DEPTH);
}

#[test]
fn top_items_carry_the_marker_attributes() {
    let sub = build(&snap(&fixture(false)), &mut |a, _| Some(a.to_string()));
    let bar = menu();
    let attrs = [
        ("x-efny-source", crate::SOURCE_MARK.to_string()),
        ("x-efny-role", "app".to_string()),
    ];
    let untitled = [
        ("x-efny-source", crate::SOURCE_MARK.to_string()),
        ("x-efny-role", "untitled".to_string()),
    ];
    append(&bar, &top_item(Some("Text Editor"), &sub, &attrs));
    append(&bar, &top_item(Some("More"), &sub, &attrs[..1]));
    append(&bar, &top_item(None, &sub, &untitled));
    let s = snap(&bar);
    assert_eq!(
        crate::SOURCE_MARK,
        format!("gtk4-menus {}", env!("CARGO_PKG_VERSION"))
    );
    for it in &s.items {
        assert_eq!(
            it.attr("x-efny-source").and_then(Variant::str).as_deref(),
            Some(crate::SOURCE_MARK)
        );
        assert_eq!(it.links[0].0, "submenu");
        assert_eq!(it.links[0].1.items.len(), 3);
    }
    assert_eq!(label(&s.items[0]).as_deref(), Some("Text Editor"));
    assert_eq!(
        s.items[0]
            .attr("x-efny-role")
            .and_then(Variant::str)
            .as_deref(),
        Some("app")
    );
    assert!(s.items[1].attr("x-efny-role").is_none());
    // An untitled item: no label attribute at all, the untitled role.
    assert_eq!(s.items.len(), 3);
    assert!(s.items[2].attr("label").is_none(), "{:?}", s.items[2]);
    assert_eq!(
        s.items[2]
            .attr("x-efny-role")
            .and_then(Variant::str)
            .as_deref(),
        Some("untitled")
    );
}

#[test]
fn action_name_validity_matches_glib() {
    for n in [
        "app.about",
        "win.efny.page.save",
        "a-b",
        "x",
        "",
        "a b",
        "a!",
        "ä",
        "a:b",
        "a_b",
        "1.2",
        ".",
    ] {
        let glib = unsafe { g_action_name_is_valid(cs(n).as_ptr()) } != 0;
        assert_eq!(actions::valid_name(n), glib, "{n:?}");
    }
}
