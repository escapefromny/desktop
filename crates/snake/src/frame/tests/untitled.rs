//! F2 (gtk4-inject-r2): an untitled menu is never a top-level and never
//! labelled with the app's name; its sections go to frame menus by
//! `frame::untitled`'s rules, each after a separator, in order, keeping
//! their items' sources and provenance.

use super::*;
use crate::frame::build_traced;
use crate::frame::roles::Role;
use crate::frame::untitled::{is_untitled, Reason, Target};
use crate::frame::votes::Rule;
use crate::menu::MenuRole;

pub(super) const APP: &str = "Foo";

pub(super) fn untitled(children: Vec<Item>) -> Item {
    menu("", children).with_role(MenuRole::Untitled { primary: false })
}

pub(super) fn at(label: &str, action: &str) -> Item {
    Item::item(label)
        .with_source(Source::AtspiAction {
            name: action.into(),
        })
        .with_provenance("harvest /doc.ui")
}

#[test]
fn which_menus_are_untitled() {
    let m = |label: &str, role: Option<MenuRole>| Item {
        role,
        ..menu(label, vec![])
    };
    for (label, role) in [
        ("", None),
        ("  ", None),
        ("_", None),
        ("Foo", None),
        ("_Foo", None),
        ("foo", None),
        (" Foo… ", None),
        ("Foo", Some(MenuRole::Own)),
        ("", Some(MenuRole::Own)),
        ("Anything", Some(MenuRole::Untitled { primary: false })),
        ("", Some(MenuRole::Untitled { primary: true })),
    ] {
        assert!(is_untitled(&m(label, role), APP), "{label:?} {role:?}");
    }
    for (label, role) in [
        ("Tools", None),
        ("Foo Tools", None),
        ("Tools", Some(MenuRole::Own)),
        // A tag naming a frame menu decides, whatever the label.
        ("", Some(MenuRole::File)),
        ("Foo", Some(MenuRole::Help)),
        ("Foo", Some(MenuRole::App)),
    ] {
        assert!(!is_untitled(&m(label, role), APP), "{label:?} {role:?}");
    }
}

#[test]
fn each_section_is_appended_to_its_target_after_the_apps_own_menu_of_that_role() {
    let file = menu("File", vec![gm("Open", "win.open")]);
    let loose = untitled(vec![
        at("Sign", "doc.digital-signing"),
        sep(),
        at("Continuous", "doc.continuous"),
        at("Plain", "doc.plain"),
        sep(),
        at("Properties", "doc.show-properties"),
    ]);
    let f = frame(vec![file, loose]);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);
    // The app's File first, then each placed section, set apart, then the
    // frame's own Close Window.
    assert_eq!(
        labels(&f, "file"),
        ["Open", "—", "Sign", "—", "Properties", "—", "Close Window"]
    );
    assert_eq!(
        labels(&f, "view"),
        ["Continuous", "Plain", "—", "[fullscreen]"]
    );
    let sign = find(&f, "file", "Sign");
    assert_eq!(
        (sign.provenance.as_str(), sign.sources.clone()),
        (
            "harvest /doc.ui",
            vec![Source::AtspiAction {
                name: "doc.digital-signing".into()
            }]
        )
    );
}

#[test]
fn the_trace_says_where_each_section_went_and_why() {
    let loose = untitled(vec![
        at("Sign", "doc.digital-signing"),
        sep(),
        // Ctrl+F is Find's key (Edit); Copy's would move it to Edit's slot.
        at("Look", "doc.look").with_accel("<Primary>f"),
        at("Print", "doc.print"),
        sep(),
        Item::item("Nothing"),
        sep(),
        sep(),
    ])
    .with_provenance("harvest /doc.ui");
    let (_, trace) = build_traced(&FrameInput {
        app_name: APP.into(),
        menus: vec![loose],
        ..FrameInput::default()
    });
    let got: Vec<_> = trace
        .iter()
        .map(|p| {
            (
                p.menu,
                p.items.clone(),
                p.target,
                p.reason,
                p.votes.iter().map(|v| (v.role, v.rule)).collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                0,
                vec!["Sign".to_string()],
                Target::Menu(Role::File),
                Reason::Majority,
                vec![(Role::File, Rule::Verb)]
            ),
            (
                0,
                vec!["Look".into(), "Print".into()],
                Target::Menu(Role::View),
                Reason::Tie,
                vec![(Role::Edit, Rule::Accel), (Role::File, Rule::Action)]
            ),
            (
                0,
                vec!["Nothing".into()],
                Target::Menu(Role::View),
                Reason::NoSignal,
                vec![]
            ),
        ]
    );
    assert!(trace.iter().all(|p| p.provenance == "harvest /doc.ui"));
}

#[test]
fn a_section_dedupe_emptied_leaves_no_section_and_no_separator() {
    let m = untitled(vec![gm("Undo", "win.undo"), sep(), at("Sign", "doc.sign")]);
    let (f, trace) = build_traced(&FrameInput {
        app_name: APP.into(),
        menus: vec![m],
        ..FrameInput::default()
    });
    // Undo's section went with it: the trace says where Undo went, and
    // has one section.
    assert_eq!(trace.len(), 2);
    assert_eq!(
        (trace[0].items.as_slice(), trace[0].reason),
        (&["Undo".to_string()][..], Reason::Slot("undo"))
    );
    assert_eq!(trace[0].target, Target::Menu(Role::Edit));
    assert_eq!(trace[1].items, ["Sign"]);
    assert_eq!(labels(&f, "edit")[0], "Undo");
}

#[test]
fn a_labelled_menu_with_no_role_stays_a_menu_of_its_own() {
    let f = frame(vec![
        menu("_Tools", vec![gm("Frob", "app.frob")]),
        menu("Foo", vec![gm("Spin", "app.spin")]),
    ]);
    assert_eq!(
        f.keys(),
        ["app", "file", "edit", "view", "other:0", "window", "help"]
    );
    assert_eq!(f.menus[4].label, "Tools");
    assert_eq!(labels(&f, "other:0"), ["Frob"]);
    assert_eq!(labels(&f, "view")[0], "Spin");
}

#[test]
fn an_untitled_menu_skips_whole_menu_detection() {
    // Whole, Save and Undo would make it a File menu by majority; by
    // section, Undo's section goes to Edit.
    let m = menu(
        "",
        vec![
            gm("Save", "win.save"),
            gm("Export", "win.export"),
            sep(),
            gm("Find", "win.find"),
        ],
    );
    let f = frame(vec![m]);
    assert_eq!(
        labels(&f, "file")[..2],
        ["Save", "Export"].map(String::from)
    );
    assert!(labels(&f, "edit").contains(&"Find".to_string()));
}
