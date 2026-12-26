//! Separators are never leading, trailing or doubled after merging.

use super::*;
use crate::frame::tidy;

fn assert_tidy(items: &[Item], whence: &str) {
    for (i, item) in items.iter().enumerate() {
        if item.is_separator() {
            assert!(i > 0, "{whence}: leading separator");
            assert!(i + 1 < items.len(), "{whence}: trailing separator");
            assert!(!items[i - 1].is_separator(), "{whence}: doubled separator");
        }
        assert_tidy(&item.children, &format!("{whence} > {}", item.label));
    }
}

#[test]
fn tidy_drops_leading_trailing_and_doubled_separators() {
    let out = tidy(vec![sep(), sep(), gm("A", "app.a"), sep(), sep(), gm("B", "app.b"), sep()]);
    let shown: Vec<_> = out.iter().map(show).collect();
    assert_eq!(shown, ["A", "—", "B"]);
    assert!(tidy(vec![sep(), sep()]).is_empty());
    assert!(tidy(vec![]).is_empty());
}

#[test]
fn tidy_cleans_prefetched_submenus() {
    let out = tidy(vec![menu("Sub", vec![sep(), dm("A", 1), sep(), sep(), dm("B", 2), sep()])]);
    let shown: Vec<_> = out[0].children.iter().map(show).collect();
    assert_eq!(shown, ["A", "—", "B"]);
}

#[test]
fn no_frame_menu_has_stray_separators_after_merging() {
    let messy = vec![
        menu("File", vec![sep(), gm("Quit", "app.quit"), sep(), gm("New", "app.new"), sep(), gm("Close", "win.close"), sep()]),
        menu("Edit", vec![sep(), gm("Undo", "win.undo"), sep(), sep(), gm("Copy", "win.copy"), sep()]),
        menu("Extras", vec![sep(), gm("About", "app.about"), sep()]),
        menu("Tools", vec![sep(), gm("Frob", "app.frob"), sep(), menu("More", vec![sep(), dm("X", 1), sep()])]),
        menu("View", vec![sep(), gm("Fullscreen", "win.fullscreen"), sep()]),
        menu("Help", vec![sep(), gm("Help", "app.help"), sep(), gm("Shortcuts", "app.shortcuts")]),
        menu("Window", vec![sep()]),
    ];
    let inputs = vec![vec![], messy.clone(), messy.into_iter().rev().collect()];
    for (n, menus) in inputs.into_iter().enumerate() {
        let f = frame(menus);
        for m in &f.menus {
            assert!(!m.items.is_empty(), "input {n}: {} is empty", m.key);
            assert_tidy(&m.items, &format!("input {n}: {}", m.key));
        }
    }
}

#[test]
fn appname_without_about_starts_with_hide() {
    let f = frame(vec![]);
    assert_eq!(labels(&f, "app")[0], "[hide-app]");
}
