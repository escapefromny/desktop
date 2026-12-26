//! R3-4: the App menu's shell builtins, in order, whatever source fills
//! the frame: Hide <App>, Hide Others, Show All, the AppName hook, then
//! Quit (R3-3).

use super::*;
use crate::frame::Convention;
use crate::menu::MenuRole;

const TAIL: [&str; 6] = [
    "[hide-app]",
    "[hide-others]",
    "[show-all]",
    "[app-extension]",
    "—",
    "[quit-app]",
];

fn built(menus: Vec<Item>, convention: Convention) -> Frame {
    build(&FrameInput {
        app_name: "Foo".into(),
        menus,
        convention,
        ..FrameInput::default()
    })
}

fn check(f: &Frame, head: &[&str]) {
    let app = labels(f, "app");
    let want: Vec<String> = head
        .iter()
        .chain(TAIL.iter())
        .map(|s| s.to_string())
        .collect();
    assert_eq!(app, want);
    // As sent: Hide Others is a builtin named "hide-others", right after
    // Hide <App>, labelled for the extension to show.
    let wire = f.render("k:app", &Exported).unwrap();
    let at = wire.iter().position(|mi| mi.builtin == "hide-app").unwrap();
    let (hide, others, all) = (&wire[at], &wire[at + 1], &wire[at + 2]);
    assert_eq!(
        [
            (hide.label.as_str(), hide.builtin.as_str()),
            (others.label.as_str(), others.builtin.as_str()),
            (all.label.as_str(), all.builtin.as_str())
        ],
        [
            ("Hide Foo", "hide-app"),
            ("Hide Others", "hide-others"),
            ("Show All", "show-all")
        ]
    );
    assert_eq!(
        (
            others.item_type.as_str(),
            others.id.as_str(),
            others.enabled
        ),
        ("builtin", "", true)
    );
    assert_eq!(
        wire.iter().filter(|mi| mi.builtin == "hide-others").count(),
        1
    );
}

#[test]
fn curated() {
    let f = built(
        vec![
            menu("App", vec![keys("Licenses", "F9")]).with_role(MenuRole::App),
            menu("File", vec![keys("Export", "<Primary>e")]).with_role(MenuRole::File),
        ],
        Convention::Gtk,
    );
    check(&f, &["Licenses", "—"]);
}

#[test]
fn exported_gmenu_and_dbusmenu() {
    let f = built(
        vec![
            menu("File", vec![gm("Save", "app.save")]),
            gm("About Foo", "app.about"),
        ],
        Convention::Gtk,
    );
    check(&f, &["About Foo", "—"]);
    let f = built(
        vec![menu("File", vec![dm("Save", 1), dm("Preferences", 2)])],
        Convention::Unknown,
    );
    check(&f, &["Preferences", "—"]);
}

#[test]
fn gtk3_in_tree_menus() {
    let node = |label: &str, path: &str| {
        Item::item(label).with_source(Source::Gtk3Node { path: path.into() })
    };
    let f = built(
        vec![menu(
            "Disk",
            vec![node("About Disks", "/1"), node("Format Disk…", "/2")],
        )],
        Convention::Gtk,
    );
    check(&f, &["About Disks", "—"]);
}

#[test]
fn the_harvest() {
    let gtk = |label: &str, action: &str| {
        Item::item(label).with_source(Source::GtkAction {
            name: action.into(),
            target: None,
        })
    };
    let f = built(
        vec![
            menu("File", vec![gtk("New Window", "app.new-window")]).with_role(MenuRole::File),
            menu(
                "Foo",
                vec![gtk("About Foo", "app.about"), gtk("Quit", "app.quit")],
            )
            .with_role(MenuRole::App),
        ],
        Convention::Gtk,
    );
    check(&f, &["About Foo", "—"]);
}

#[test]
fn the_standard_menu_and_an_app_snake_knows_nothing_of() {
    let f = built(vec![], Convention::Gtk);
    check(&f, &[]);
    let f = built(vec![], Convention::Unknown);
    check(&f, &[]);
}
