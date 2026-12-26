use super::fake::{FakeTree, ROLE_BUTTON, ROLE_PANEL};
use crate::atspi::{is_gaction_name, walk, CallError, Limits, NodeRef};

fn tree() -> (FakeTree, NodeRef) {
    let t = FakeTree::new();
    let app = t.app(":1.1", 100, "a");
    let f = t.frame(&app, "/f", "Win", &["win.open", "window.close"]);
    (t, f)
}

#[test]
fn gaction_names() {
    for ok in [
        "win.open",
        "app.quit",
        "page.save-as",
        "settings.show-line-numbers",
        "a.b.c",
    ] {
        assert!(is_gaction_name(ok), "{ok}");
    }
    for bad in [
        "click",
        "activate",
        "",
        ".x",
        "x.",
        "win.open file",
        "press",
    ] {
        assert!(!is_gaction_name(bad), "{bad:?}");
    }
}

#[tokio::test]
async fn keeps_the_frame_and_descendants_with_gaction_names_in_bfs_order() {
    let (t, f) = tree();
    let panel = t.node(&f, "/p", ROLE_PANEL, "", None);
    let deep = t.node(&panel, "/deep", ROLE_PANEL, "", Some(&["image.rotate"]));
    let button = t.node(&f, "/b", ROLE_BUTTON, "Menu", Some(&["click"]));
    let text = t.node(&f, "/t", 61, "", Some(&["clipboard.copy", "text.undo"]));
    let w = walk(&t, &f, Limits::default()).await.unwrap();
    let (found, stats) = (w.found, w.stats);
    let nodes: Vec<_> = found
        .iter()
        .map(|x| (x.node.path.as_str(), x.depth))
        .collect();
    assert_eq!(nodes, vec![("/f", 0), ("/t", 1), ("/deep", 2)]);
    assert_eq!(found[1].actions, vec!["clipboard.copy", "text.undo"]);
    assert_eq!(stats.visited, 5);
    assert_eq!(stats.action_nodes, 3);
    assert!(!stats.truncated);
    let _ = (deep, button, text);
}

#[tokio::test]
async fn keeps_a_frame_with_an_empty_list_but_not_one_without_the_interface() {
    let t = FakeTree::new();
    let app = t.app(":1.1", 100, "a");
    let f = t.frame(&app, "/f", "Win", &[]);
    let found = walk(&t, &f, Limits::default()).await.unwrap().found;
    assert_eq!(
        found.len(),
        1,
        "a frame with Action is kept even when empty"
    );
    // GTK3 frames have no Action interface.
    let g = t.node(&app, "/g", 23, "GTK3", None);
    t.node(&g, "/g/b", ROLE_BUTTON, "About", Some(&["click"]));
    let w = walk(&t, &g, Limits::default()).await.unwrap();
    let (found, stats) = (w.found, w.stats);
    assert!(found.is_empty());
    assert_eq!(stats.visited, 2);
}

#[tokio::test]
async fn depth_limit_truncates() {
    let (t, f) = tree();
    let mut parent = f.clone();
    for d in 1..=5 {
        parent = t.node(
            &parent,
            &format!("/n{d}"),
            ROLE_PANEL,
            "",
            Some(&[&format!("lvl.d{d}")]),
        );
    }
    let limits = Limits {
        max_depth: 3,
        ..Limits::default()
    };
    let w = walk(&t, &f, limits).await.unwrap();
    let (found, stats) = (w.found, w.stats);
    assert_eq!(found.iter().map(|x| x.depth).max(), Some(3));
    assert_eq!(found.len(), 4);
    assert!(stats.truncated);
}

#[tokio::test]
async fn node_limit_truncates() {
    let (t, f) = tree();
    for i in 0..10 {
        t.node(&f, &format!("/c{i}"), ROLE_PANEL, "", Some(&["x.y"]));
    }
    let limits = Limits {
        max_nodes: 4,
        ..Limits::default()
    };
    let w = walk(&t, &f, limits).await.unwrap();
    let (found, stats) = (w.found, w.stats);
    assert_eq!(stats.visited, 4);
    assert_eq!(found.len(), 4);
    assert!(stats.truncated);
}

#[tokio::test]
async fn action_node_limit_truncates_but_keeps_visiting() {
    let (t, f) = tree();
    for i in 0..5 {
        t.node(&f, &format!("/c{i}"), ROLE_PANEL, "", Some(&["x.y"]));
    }
    let limits = Limits {
        max_action_nodes: 2,
        ..Limits::default()
    };
    let w = walk(&t, &f, limits).await.unwrap();
    let (found, stats) = (w.found, w.stats);
    assert_eq!(found.len(), 2);
    assert_eq!(stats.visited, 6);
    assert!(stats.truncated);
}

#[tokio::test]
async fn a_failing_descendant_is_skipped() {
    let (t, f) = tree();
    let bad = t.node(&f, "/bad", ROLE_PANEL, "", Some(&["a.b"]));
    t.node(&bad, "/bad/kid", ROLE_PANEL, "", Some(&["c.d"]));
    let good = t.node(&f, "/good", ROLE_PANEL, "", Some(&["e.f"]));
    t.fail("interfaces", &bad, CallError::NotSupported("going".into()));
    let found = walk(&t, &f, Limits::default()).await.unwrap().found;
    let paths: Vec<_> = found.iter().map(|x| x.node.clone()).collect();
    assert_eq!(paths, vec![f, good]);
}

#[tokio::test]
async fn a_failing_frame_or_bus_fails_the_walk() {
    let (t, f) = tree();
    t.fail("children", &f, CallError::Gone("frame".into()));
    assert!(matches!(
        walk(&t, &f, Limits::default()).await,
        Err(CallError::Gone(_))
    ));
    t.clear_failures();
    let kid = t.node(&f, "/k", ROLE_PANEL, "", Some(&["a.b"]));
    t.fail("actions", &kid, CallError::Transport("eof".into()));
    assert!(matches!(
        walk(&t, &f, Limits::default()).await,
        Err(CallError::Transport(_))
    ));
}

/// The review's cycle probe (A1-4): a child links back to the frame. Each
/// node is visited and kept once, not once per path down to the limits.
#[tokio::test]
async fn a_cycle_is_walked_once() {
    let (t, f) = tree();
    let kid = t.node(&f, "/k", ROLE_PANEL, "", Some(&["kid.poke"]));
    t.link(&kid, &f);
    // A node listed under two parents is visited once too.
    let shared = t.node(&kid, "/shared", ROLE_PANEL, "", Some(&["s.x"]));
    t.link(&f, &shared);
    let w = walk(&t, &f, Limits::default()).await.unwrap();
    let (found, stats) = (w.found, w.stats);
    let paths: Vec<_> = found.iter().map(|x| x.node.path.as_str()).collect();
    assert_eq!(paths, vec!["/f", "/k", "/shared"]);
    assert_eq!(stats.visited, 3);
    assert!(!stats.truncated);
    assert_eq!(t.count("actions"), 3);
}

/// The review's foreign-child probe (A1-4): another application's frame
/// linked as a child is neither visited nor kept.
#[tokio::test]
async fn a_child_on_another_bus_is_not_followed() {
    let (t, f) = tree();
    let other = t.app(":1.9", 900, "other");
    let of = t.frame(&other, "/of", "Other", &["win.delete-everything"]);
    t.link(&f, &of);
    let w = walk(&t, &f, Limits::default()).await.unwrap();
    let (found, stats) = (w.found, w.stats);
    let kept: Vec<_> = found.iter().map(|x| x.node.to_string()).collect();
    assert_eq!(kept, vec![":1.1:/f"]);
    assert_eq!(stats.visited, 1);
    assert_eq!(t.count("interfaces"), 1, "{of} never called");
}

/// The walk captures the deepest FOCUSED node and its kept ancestors; a
/// focused node that is not kept (lists no GAction) still gets the chain
/// of its kept ancestors.
#[tokio::test]
async fn the_walk_captures_the_focused_node_and_its_kept_ancestors() {
    use crate::atspi::STATE_FOCUSED;
    let (t, f) = tree();
    let side = t.node(&f, "/side", ROLE_PANEL, "", Some(&["clipboard.copy"]));
    let page = t.node(&f, "/page", ROLE_PANEL, "", Some(&["page.zoom-in"]));
    let mid = t.node(&page, "/mid", ROLE_PANEL, "", None);
    let text = t.node(&mid, "/text", 61, "", Some(&["clipboard.copy"]));
    t.set_state(&text, STATE_FOCUSED);
    let w = walk(&t, &f, Limits::default()).await.unwrap();
    let paths: Vec<_> = w.found.iter().map(|x| x.node.path.as_str()).collect();
    assert_eq!(paths, vec!["/f", "/side", "/page", "/text"]);
    assert_eq!(w.found[3].ancestors, vec![2, 0]);
    assert_eq!(w.found[1].ancestors, vec![0]);
    assert_eq!(w.focus.node, Some(text.clone()));
    assert_eq!(w.focus.chain, vec![3, 2, 0]);

    t.set_state(&text, 0);
    let button = t.node(&mid, "/button", ROLE_BUTTON, "", Some(&["click"]));
    t.set_state(&button, STATE_FOCUSED);
    let w = walk(&t, &f, Limits::default()).await.unwrap();
    assert_eq!(w.focus.node, Some(button));
    assert_eq!(w.focus.chain, vec![2, 0]);
    let _ = side;
}

#[tokio::test]
async fn no_focused_node_is_an_empty_capture() {
    let (t, f) = tree();
    t.node(&f, "/k", ROLE_PANEL, "", Some(&["clipboard.copy"]));
    let w = walk(&t, &f, Limits::default()).await.unwrap();
    assert_eq!(w.focus, crate::atspi::Focus::default());
}

/// A1-15: a toolkit that marks a focused container FOCUSED as well as the
/// widget inside it: the capture is the deepest FOCUSED node, whatever the
/// walk met first, and its chain starts there.
#[tokio::test]
async fn the_deepest_focused_node_wins_over_a_focused_container() {
    use crate::atspi::STATE_FOCUSED;
    let (t, f) = tree();
    let page = t.node(&f, "/page", ROLE_PANEL, "", Some(&["page.zoom-in"]));
    let mid = t.node(&page, "/mid", ROLE_PANEL, "", None);
    let text = t.node(&mid, "/text", 61, "", Some(&["clipboard.copy"]));
    let other = t.node(&f, "/other", ROLE_PANEL, "", Some(&["text.undo"]));
    for n in [&page, &mid, &text, &other] {
        t.set_state(n, STATE_FOCUSED);
    }
    let w = walk(&t, &f, Limits::default()).await.unwrap();
    let paths: Vec<_> = w.found.iter().map(|x| x.node.path.as_str()).collect();
    assert_eq!(paths, vec!["/f", "/page", "/other", "/text"]);
    assert_eq!(w.focus.node, Some(text));
    assert_eq!(w.focus.chain, vec![3, 1, 0]);
}
