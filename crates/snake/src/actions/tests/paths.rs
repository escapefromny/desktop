//! Action paths, detailed names, and what an `x:` activation calls.

use super::{ov, plain, stateful, table};
use crate::actions::activate::plan;
use crate::actions::{action_name_is_valid, detailed, split_detailed, ActionPaths};

fn paths() -> ActionPaths {
    ActionPaths { bus_name: ":1.5".into(), app_path: "/org/app".into(), win_path: "/org/app/window/2".into() }
}

#[test]
fn focus_gives_paths_only_with_a_bus_name_and_a_group() {
    assert_eq!(ActionPaths::from_focus(":1.5", "/a", ""), Some(ActionPaths {
        bus_name: ":1.5".into(),
        app_path: "/a".into(),
        win_path: String::new(),
    }));
    assert!(ActionPaths::from_focus(":1.5", "", "/w").is_some());
    assert_eq!(ActionPaths::from_focus("", "/a", "/w"), None);
    assert_eq!(ActionPaths::from_focus(":1.5", "", ""), None);
}

#[test]
fn scoped_names_locate_their_group() {
    let p = paths();
    assert_eq!(p.locate("app.quit"), Some(("/org/app", "quit")));
    assert_eq!(p.locate("win.close"), Some(("/org/app/window/2", "close")));
    assert_eq!(p.locate("app.zoom.in"), Some(("/org/app", "zoom.in")));
    for name in ["unity.quit", "page.save", "quit", "app.", ""] {
        assert_eq!(p.locate(name), None, "{name}");
    }
    let no_win = ActionPaths { win_path: String::new(), ..paths() };
    assert_eq!(no_win.locate("win.close"), None);
}

#[test]
fn detailed_names_split_into_name_and_target() {
    assert_eq!(split_detailed("app.quit"), Some(("app.quit", None)));
    assert_eq!(split_detailed("win.mode::dark"), Some(("win.mode", Some("dark"))));
    assert_eq!(split_detailed("win.mode::"), Some(("win.mode", Some(""))));
    assert_eq!(split_detailed("win.open::a::b c"), Some(("win.open", Some("a::b c"))));
    for bad in ["", "quit", "app.", ".quit", "app.qu it", "::dark", "app:quit", "app.quit:x", "app.ü"] {
        assert_eq!(split_detailed(bad), None, "{bad}");
    }
    // The target is checked later, against the action's parameter type.
    assert_eq!(split_detailed("win.zoom::5"), Some(("win.zoom", Some("5"))));
}

#[test]
fn action_names_are_valid_as_glib_takes_them_and_without_empty_parts() {
    for good in ["app.quit", "win.show-help-overlay", "app.a.b", "app.-", "win.zoom-in2", "A.B", "app.1"] {
        assert!(action_name_is_valid(good), "{good}");
        assert!(split_detailed(good).is_some(), "{good}");
    }
    // A name of one part is valid but not scoped, so no x: name.
    assert!(action_name_is_valid("quit"));
    assert_eq!(split_detailed("quit"), None);
    for bad in [
        "", ".", "..", "app..quit", "app.a..b", ".app.quit", "app.quit.", "app.", ".quit",
        "app.qu it", "app.quit!", "app_quit.x", "app.ü", "app.quit\n", "app/quit.x",
    ] {
        assert!(!action_name_is_valid(bad), "{bad:?}");
        assert_eq!(split_detailed(bad), None, "{bad:?}");
        assert_eq!(split_detailed(&format!("{bad}::x")), None, "{bad:?}::x");
    }
    assert_eq!(detailed("app.quit", None), "app.quit");
    assert_eq!(detailed("win.mode", Some("dark")), "win.mode::dark");
    assert_eq!(split_detailed(&detailed("win.mode", Some("a::b"))), Some(("win.mode", Some("a::b"))));
}

#[test]
fn activation_calls_the_group_with_the_targets_parameter() {
    let p = paths();
    let t = table(&[("app.quit", plain(true)), ("win.mode", stateful("s", ov("light"))), ("win.zoom", stateful("i", ov(1i32)))]);
    assert_eq!(plan(&p, "app.quit", &t), Ok(("/org/app", "quit", None)));
    assert_eq!(plan(&p, "win.mode::dark", &t), Ok(("/org/app/window/2", "mode", Some(ov("dark")))));
    assert_eq!(plan(&p, "win.zoom::3", &t), Ok(("/org/app/window/2", "zoom", Some(ov(3i32)))));
}

#[test]
fn activation_is_refused_when_it_cannot_be_right() {
    let p = paths();
    let t = table(&[
        ("app.quit", plain(true)),
        ("app.off", plain(false)),
        ("win.mode", stateful("s", ov("light"))),
        ("win.zoom", stateful("i", ov(1i32))),
    ]);
    let refused = |d: &str| plan(&p, d, &t).unwrap_err();
    assert!(refused("quit").contains("malformed"));
    assert!(refused("page.save").contains("not in an exported group"));
    assert!(refused("app.kill").contains("not exported"));
    assert!(refused("app.off").contains("disabled"));
    assert!(refused("app.quit::now").contains("takes no parameter"));
    assert!(refused("win.mode").contains("needs a parameter of type s"));
    assert!(refused("win.zoom::big").contains("is not a i"));
}
