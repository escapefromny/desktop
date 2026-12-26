use super::fake::strings;
use crate::atspi::Focus;
use crate::atspi::{is_widget_scoped, presence_means_enabled, union, ActionLoc, NodeInfo, NodeRef};

/// Kept nodes: the frame (depth 0), then the others at depth 1.
fn nodes(n: usize) -> Vec<NodeInfo> {
    (0..n)
        .map(|i| NodeInfo {
            node: NodeRef::new(":1.1", format!("/n{i}")),
            depth: usize::from(i > 0),
        })
        .collect()
}

fn focused(chain: &[usize]) -> Focus {
    Focus {
        node: Some(NodeRef::new(":1.1", format!("/n{}", chain[0]))),
        chain: chain.to_vec(),
        active: true,
    }
}

fn loc(node: usize, index: i32, also_on: &[usize]) -> ActionLoc {
    ActionLoc {
        node,
        index,
        also_on: also_on.to_vec(),
    }
}

/// The review's probe, as lists: a frame, a selectable label and a focused
/// text view; the label comes first in walk order.
fn probe() -> Vec<Vec<String>> {
    vec![
        strings(&["win.open", "page.zoom-in"]),
        strings(&["selection.select-all", "clipboard.copy", "link.open"]),
        strings(&["clipboard.copy", "selection.select-all", "page.zoom-in"]),
    ]
}

#[test]
fn widget_actions_resolve_on_the_focused_node_never_a_sibling() {
    let (map, skipped) = union(&probe(), &focused(&[2, 0]), &nodes(3));
    assert_eq!(skipped, 0);
    assert_eq!(map["selection.select-all"], loc(2, 1, &[]));
    assert_eq!(map["clipboard.copy"], loc(2, 0, &[]));
    // The label is not on the focus chain: its link.open is not offered.
    assert!(!map.contains_key("link.open"));
    // Other actions: the focus chain first, then walk order.
    assert_eq!(map["page.zoom-in"], loc(2, 2, &[0]));
    assert_eq!(map["win.open"], loc(0, 0, &[]));
}

#[test]
fn with_no_focused_node_widget_actions_are_not_offered() {
    let (map, _) = union(&probe(), &Focus::default(), &nodes(3));
    assert!(!map.contains_key("selection.select-all"));
    assert!(!map.contains_key("clipboard.copy"));
    assert_eq!(map["page.zoom-in"], loc(0, 1, &[2]));
    assert_eq!(map["win.open"], loc(0, 0, &[]));
    // The frame is an ancestor of any focus: its widget actions stand.
    let lists = vec![strings(&["clipboard.paste"]), strings(&["clipboard.copy"])];
    let (map, _) = union(&lists, &Focus::default(), &nodes(2));
    assert_eq!(map["clipboard.paste"], loc(0, 0, &[]));
    assert!(!map.contains_key("clipboard.copy"));
}

#[test]
fn the_nearest_ancestor_on_the_chain_runs_it() {
    // Focus on node 3, whose kept ancestors are 2 then the frame; node 1
    // is a sibling branch.
    let lists = vec![
        strings(&["selection.select-all"]),
        strings(&["selection.select-all"]),
        strings(&["selection.select-all", "menu.popup"]),
        strings(&["menu.popup"]),
    ];
    let (map, _) = union(&lists, &focused(&[3, 2, 0]), &nodes(4));
    assert_eq!(map["selection.select-all"], loc(2, 0, &[0]));
    assert_eq!(map["menu.popup"], loc(3, 0, &[2]));
}

#[test]
fn an_apps_own_widget_class_group_falls_back_to_walk_order() {
    // panel.poke on a sibling of the focused node is still offered.
    let lists = vec![
        strings(&["win.ping"]),
        strings(&["panel.poke"]),
        strings(&["clipboard.copy"]),
    ];
    let (map, _) = union(&lists, &focused(&[2, 0]), &nodes(3));
    assert_eq!(map["panel.poke"], loc(1, 0, &[]));
}

#[test]
fn index_counts_skipped_names_so_doaction_hits_the_right_entry() {
    let lists = vec![strings(&["click", "activate", "win.open"])];
    let (map, skipped) = union(&lists, &Focus::default(), &nodes(1));
    assert_eq!(skipped, 2);
    assert_eq!(map["win.open"].index, 2);
    assert!(!map.contains_key("click"));
}

#[test]
fn a_name_listed_twice_on_one_node_keeps_the_first_index() {
    let lists = vec![strings(&["a.x", "a.x"]), strings(&["a.x", "a.x"])];
    let (map, _) = union(&lists, &Focus::default(), &nodes(2));
    assert_eq!(map["a.x"], loc(0, 0, &[1]));
}

#[test]
fn empty_lists_give_an_empty_map() {
    let (map, skipped) = union(&[vec![], vec![]], &Focus::default(), &nodes(2));
    assert!(map.is_empty());
    assert_eq!(skipped, 0);
    let (map, _) = union(&[], &Focus::default(), &[]);
    assert!(map.is_empty());
}

#[test]
fn widget_scoped_groups() {
    for name in [
        "clipboard.copy",
        "selection.select-all",
        "text.undo",
        "misc.insert-emoji",
        "menu.popup",
        "link.open",
        "buffer.select-line",
        "spelling.add",
        "list.select-all",
        "listitem.select",
        "color.select",
        "source.change-case",
    ] {
        assert!(is_widget_scoped(name), "{name}");
    }
    for name in [
        "win.open",
        "app.quit",
        "page.zoom-in",
        "window.close",
        "default.activate",
        "panel.poke",
        "clipboard",
    ] {
        assert!(!is_widget_scoped(name), "{name}");
    }
}

#[test]
fn presence_is_not_enabled_for_cut_and_copy_only() {
    assert!(!presence_means_enabled("clipboard.cut"));
    assert!(!presence_means_enabled("clipboard.copy"));
    for name in [
        "clipboard.paste",
        "text.undo",
        "win.open",
        "selection.select-all",
    ] {
        assert!(presence_means_enabled(name), "{name}");
    }
}
