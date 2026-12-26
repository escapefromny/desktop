//! Rule 1 of untitled-menu placement as the trace reports it
//! (gtk4-inject-r4 H; it was F2's whole-menu rule): the app-level
//! commands of an untitled menu go to their places one by one, and every
//! section left is placed by vote, whether the menu is the app's primary
//! menu or holds About, Preferences or Quit. `rule1_items` checks the
//! frame itself.

use super::untitled::{at, untitled, APP};
use super::*;
use crate::frame::build_traced;
use crate::frame::roles::Role;
use crate::frame::untitled::{Placement, Reason, Target};
use crate::menu::MenuRole;

fn traced(menus: Vec<Item>) -> (Frame, Vec<Placement>) {
    build_traced(&FrameInput {
        app_name: APP.into(),
        menus,
        ..FrameInput::default()
    })
}

/// (first item, target, reason) of each entry of the trace.
fn got(trace: &[Placement]) -> Vec<(String, Target, Reason)> {
    trace
        .iter()
        .map(|p| (p.items[0].clone(), p.target, p.reason))
        .collect()
}

fn e(item: &str, target: Target, reason: Reason) -> (String, Target, Reason) {
    (item.into(), target, reason)
}

const FILE: Target = Target::Menu(Role::File);
const VIEW: Target = Target::Menu(Role::View);
const HELP: Target = Target::Menu(Role::Help);

#[test]
fn rule_1_a_primary_menu_is_placed_section_by_section() {
    let primary = menu(
        "",
        vec![at("Sign", "doc.sign"), sep(), at("Zoom", "doc.zoom")],
    )
    .with_role(MenuRole::Untitled { primary: true });
    let (f, trace) = traced(vec![primary]);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);
    assert_eq!(
        got(&trace),
        [
            e("Sign", FILE, Reason::Majority),
            e("Zoom", VIEW, Reason::Majority)
        ]
    );
    assert!(trace.iter().all(|p| p.primary && p.menu == 0), "{trace:?}");
    assert!(!labels(&f, "app").contains(&"Sign".to_string()));
}

#[test]
fn rule_1_a_menu_holding_about_preferences_or_quit_is_placed_section_by_section() {
    // Preferences, a direct child, takes the frame's place by dedupe; the
    // rest of its section and the other section are voted.
    let m = menu(
        "",
        vec![
            at("Sign", "doc.sign"),
            sep(),
            gm("Prefs", "app.preferences"),
            at("Frob", "doc.frob"),
        ],
    );
    let (f, trace) = traced(vec![m]);
    assert_eq!(
        got(&trace),
        [
            e("Prefs", Target::App, Reason::Slot("preferences")),
            e("Sign", FILE, Reason::Majority),
            e("Frob", VIEW, Reason::NoSignal)
        ]
    );
    assert!(!trace[0].primary);
    assert_eq!(labels(&f, "app")[..2], ["Prefs", "—"].map(String::from));
    for action in [
        "app.about",
        "app.quit",
        "app.show-preferences",
        "app.settings",
        "app.show-about",
    ] {
        let (_, trace) = traced(vec![menu(
            "Foo",
            vec![at("Sign", "doc.sign"), sep(), gm("It", action)],
        )]);
        assert!(
            matches!(trace[0].reason, Reason::Slot(_)),
            "{action}: {trace:?}"
        );
        assert_eq!(
            got(&trace)[1..],
            [e("Sign", FILE, Reason::Majority)],
            "{action}"
        );
    }
    // By label alone ("About" run by a keystroke): dedupe's About too.
    let (_, trace) = traced(vec![untitled(vec![
        at("Sign", "doc.sign"),
        sep(),
        keys("About", "F12"),
    ])]);
    assert_eq!(
        got(&trace),
        [
            e("About", Target::App, Reason::Slot("about")),
            e("Sign", FILE, Reason::Majority)
        ]
    );
}

/// RB2-3 and dedupe: dedupe moves a direct child matched by its action in
/// any scope, as it does in every menu (`win.about` is the frame's About
/// there too); rule 1 itself takes only app-level scopes. So a section is
/// never placed because of one of these.
#[test]
fn rule_1_counts_only_app_scoped_commands() {
    for action in [
        "win.about",
        "doc.settings",
        "win.preferences",
        "win.show-preferences",
        "window.quit",
        "about",
        "appx.about",
    ] {
        let (_, trace) = traced(vec![untitled(vec![
            at("Sign", "doc.sign"),
            sep(),
            gm("It", action),
        ])]);
        let sections: Vec<_> = trace.iter().filter(|p| p.reason.is_vote()).collect();
        assert_eq!(sections.len(), 1, "{action}: {trace:?}");
        assert_eq!(
            (sections[0].target, sections[0].reason),
            (FILE, Reason::Majority),
            "{action}"
        );
        assert!(
            trace
                .iter()
                .all(|p| !matches!(p.reason, Reason::AppCommand(_))),
            "{action}: {trace:?}"
        );
    }
    // The review's probe: the Zoom section is the view's; Page Settings
    // (`doc.settings`) is dedupe's Preferences, as in any menu.
    let m = untitled(vec![
        gm("Zoom In", "win.zoom-in"),
        gm("Zoom Out", "win.zoom-out"),
        sep(),
        gm("Page Settings", "doc.settings"),
    ]);
    let (f, trace) = traced(vec![m]);
    assert_eq!(
        got(&trace),
        [
            e("Page Settings", Target::App, Reason::Slot("preferences")),
            e("Zoom In", VIEW, Reason::Majority)
        ]
    );
    assert!(labels(&f, "view").contains(&"Zoom In".to_string()));
}

#[test]
fn rule_1_looks_into_submenus() {
    let m = untitled(vec![
        at("Sign", "doc.sign"),
        sep(),
        menu("More", vec![gm("About Foo", "app.about")]),
        sep(),
        menu(
            "Extra",
            vec![gm("Keys", "win.show-help-overlay"), at("Frob", "doc.frob")],
        ),
    ]);
    let (_, trace) = traced(vec![m]);
    assert_eq!(
        got(&trace),
        [
            e("About Foo", Target::App, Reason::AppCommand("about")),
            e("Keys", HELP, Reason::AppCommand("shortcuts")),
            e("Sign", FILE, Reason::Majority),
            // More emptied and went; Extra keeps Frob.
            e("Extra", VIEW, Reason::NoSignal)
        ]
    );
}

#[test]
fn rule_1_reports_a_command_shown_already() {
    let help = menu("Help", vec![gm("Help", "app.help")]);
    let m = untitled(vec![
        at("Sign", "doc.sign"),
        sep(),
        menu(
            "More",
            vec![gm("Manual", "app.help"), gm("Quit", "app.quit")],
        ),
    ]);
    let (_, trace) = traced(vec![help, m]);
    assert_eq!(
        got(&trace),
        [
            e("Manual", HELP, Reason::Shown("help")),
            e("Quit", Target::App, Reason::AppCommand("quit")),
            e("Sign", FILE, Reason::Majority)
        ]
    );
    // Each untitled menu's entries together, in the source's order.
    let a = untitled(vec![at("Sign", "doc.sign")]);
    let b = untitled(vec![
        menu("More", vec![gm("About Foo", "app.about")]),
        sep(),
        at("Zoom", "doc.zoom"),
    ]);
    let (_, trace) = traced(vec![a, b]);
    let order: Vec<_> = trace
        .iter()
        .map(|p| (p.menu, p.items[0].as_str()))
        .collect();
    assert_eq!(order, [(0, "Sign"), (1, "About Foo"), (1, "Zoom")]);
}

#[test]
fn the_reasons_describe_themselves() {
    assert_eq!(
        Reason::Slot("about").describe(),
        "the frame's place for about"
    );
    assert_eq!(
        Reason::AppCommand("help").describe(),
        "rule 1, the app's help"
    );
    assert_eq!(
        Reason::Shown("quit").describe(),
        "rule 1, the app's quit, shown already: left out"
    );
    assert_eq!(Reason::NoSignal.describe(), "no votes, so View");
    assert!([Reason::Majority, Reason::Tie, Reason::NoSignal]
        .iter()
        .all(|r| r.is_vote()));
    assert!([
        Reason::Slot("x"),
        Reason::AppCommand("x"),
        Reason::Shown("x")
    ]
    .iter()
    .all(|r| !r.is_vote()));
}

#[test]
fn only_dedupes_winners_get_a_slot_line() {
    // A second `win.undo` is a true duplicate, dropped; Close Tab
    // (Ctrl+W) matches Close Window by its keystroke only, loses to the
    // action, and stays in its section: neither took a frame's place.
    let m = untitled(vec![
        gm("Undo", "win.undo"),
        gm("Undo", "win.undo"),
        keys("Close Tab", "<Control>w"),
        gm("Close Window", "win.close-window"),
    ]);
    let (_, trace) = traced(vec![m]);
    let slots: Vec<_> = got(&trace).into_iter().filter(|(_, _, r)| matches!(r, Reason::Slot(_))).collect();
    let edit = Target::Menu(Role::Edit);
    assert_eq!(slots, [e("Undo", edit, Reason::Slot("undo")), e("Close Window", FILE, Reason::Slot("close-window"))]);
    let sections: Vec<_> = trace.iter().filter(|p| p.reason.is_vote()).map(|p| p.items.clone()).collect();
    assert_eq!(sections, [vec!["Close Tab".to_string()]]);
}
