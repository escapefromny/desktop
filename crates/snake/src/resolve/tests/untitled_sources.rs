//! F2 (gtk4-inject-r2): Papers' untitled document menu through the other
//! sources that can give an untitled menu: the gtk4-menus module's export
//! (a top-level item with no label, marked `x-efny-role` = `untitled`),
//! and a GTK3 menu read through AT-SPI with no title. Neither ever puts a
//! menu named for the app on the bar.

use std::collections::HashMap;

use super::untitled_papers::NAME;
use super::*;
use crate::atspi::gtk3::{Gtk3Item, Gtk3Menu, ItemKind, MenuOrigin};
use crate::atspi::NodeRef;
use crate::frame::roles::Role;
use crate::frame::untitled::{Reason, Target};
use crate::gmenu::Marker;
use crate::resolve::exported::marked_menus;
use crate::menu::wire::Origin;
use crate::model::MenuItem;
use zbus::zvariant::{OwnedValue, Value};

const SOURCE: &str = "gtk4-menus 0.1.0";

fn leaf(label: &str, action: &str) -> MenuItem {
    MenuItem {
        id: format!("g:{action}"),
        label: label.into(),
        item_type: "item".into(),
        enabled: true,
        action: action.into(),
        ..MenuItem::default()
    }
}

fn separator() -> MenuItem {
    MenuItem {
        item_type: "separator".into(),
        ..MenuItem::default()
    }
}

fn submenu(label: &str, children: Vec<MenuItem>) -> MenuItem {
    MenuItem {
        label: label.into(),
        item_type: "submenu".into(),
        enabled: true,
        children,
        ..MenuItem::default()
    }
}

fn marks(role: &str) -> Marker {
    let ov = |s: &str| OwnedValue::try_from(Value::from(s)).unwrap();
    Marker::of(&HashMap::from([
        ("x-efny-source".to_string(), ov(SOURCE)),
        ("x-efny-role".to_string(), ov(role)),
    ]))
}

/// The menubar the module exports for Papers: its primary menu marked
/// `app`, and the document menu, which has no title, marked `untitled`
/// (read as `daemon::frame_source` reads a marked menubar).
fn exported() -> Vec<Item> {
    let primary = submenu(
        NAME,
        vec![
            leaf("Open…", "win.open"),
            separator(),
            leaf("Night Mode", "win.night-mode"),
            separator(),
            leaf("About Document Viewer", "app.about"),
        ],
    );
    let p = |a: &str| format!("win.efny.{a}");
    let document = submenu(
        "",
        vec![
            leaf("Print…", &p("doc.print")),
            leaf("Fullscreen", "win.fullscreen"),
            leaf("Present as Slideshow", "win.presentation"),
            separator(),
            leaf("Sign Digitally…", &p("doc.digital-signing")),
            separator(),
            leaf("Open a Copy", &p("doc.open-copy")),
            leaf("Open With…", &p("doc.open-with")),
            leaf("Save As…", &p("doc.save-as")),
            separator(),
            leaf("Continuous", &p("doc.continuous")),
            leaf("Dual", &p("doc.dual-page")),
            leaf("Odd Pages Left", &p("doc.dual-odd-left")),
            leaf("Right to Left Document", &p("doc.rtl")),
            separator(),
            leaf("Rotate ⤵", &p("doc.rotate-right")),
            separator(),
            leaf("Document Properties", &p("doc.show-properties")),
        ],
    );
    marked_menus(
        &[(primary, marks("app")), (document, marks("untitled"))],
        Origin::GMenu,
    )
}

fn built(menus: Vec<Item>) -> (Frame, Vec<crate::frame::untitled::Placement>) {
    frame::build_traced(&FrameInput {
        app_name: NAME.into(),
        menus,
        ..FrameInput::default()
    })
}

fn section_of<'a>(
    trace: &'a [crate::frame::untitled::Placement],
    first: &str,
) -> &'a crate::frame::untitled::Placement {
    trace
        .iter()
        .find(|p| p.items.first().map(String::as_str) == Some(first))
        .unwrap_or_else(|| panic!("no section {first}: {trace:?}"))
}

#[test]
fn papers_via_the_gtk4_menus_untitled_mark() {
    let menus = exported();
    // The document menu, after what the primary menu was split into.
    assert_eq!(
        menus.last().unwrap().role,
        Some(crate::menu::MenuRole::Untitled { primary: false })
    );
    let (f, trace) = built(menus);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);
    assert!(f.menus.iter().all(|m| m.key == "app" || m.label != NAME));
    let file = Target::Menu(Role::File);
    let view = Target::Menu(Role::View);
    assert_eq!(section_of(&trace, "Sign Digitally…").target, file);
    assert_eq!(section_of(&trace, "Document Properties").target, file);
    let toggles = section_of(&trace, "Continuous");
    assert_eq!(
        toggles.items,
        [
            "Continuous",
            "Dual",
            "Odd Pages Left",
            "Right to Left Document"
        ]
    );
    assert_eq!((toggles.target, toggles.reason), (view, Reason::Majority));
    assert_eq!(section_of(&trace, "Open a Copy").target, file);
    assert_eq!(section_of(&trace, "Rotate ⤵").target, view);
    // Print and Present as Slideshow (Fullscreen went to its slot): one
    // File and one View vote, a tie: View.
    let first = section_of(&trace, "Print…");
    assert_eq!((first.target, first.reason), (view, Reason::Tie));
    // The module stays the items' provenance where they land.
    let sign = find(&f, "Sign Digitally…");
    assert_eq!(sign.provenance, SOURCE);
    assert_eq!(
        sign.sources,
        [Source::GMenu {
            action: "win.efny.doc.digital-signing".into(),
            target: None
        }]
    );
}

#[test]
fn an_unmarked_or_forged_untitled_mark_is_just_an_exported_menu() {
    // Without the source mark the role is ignored, but a menu with no
    // label is still untitled by its label: never a top-level.
    let unmarked: Vec<Item> = exported()
        .into_iter()
        .map(|mut m| {
            m.role = None;
            m
        })
        .collect();
    let (f, trace) = built(unmarked);
    assert!(
        f.menus
            .iter()
            .all(|m| m.key == "app" || (!m.label.is_empty() && m.label != NAME)),
        "{:?}",
        f.keys()
    );
    assert!(!trace.is_empty());
}

fn node(path: &str) -> NodeRef {
    NodeRef::new(":1.5", path)
}

fn it(label: &str, path: &str, kind: ItemKind, accel: Option<&str>) -> Gtk3Item {
    Gtk3Item {
        label: label.into(),
        mnemonic: None,
        accel: accel.map(String::from),
        enabled: true,
        kind,
        node: node(path),
    }
}

/// A GTK3 app's menu button with no title, read through AT-SPI: GTK names
/// it "Menu" (RB2-1), which is no title. Its items run by their nodes (no
/// action names), so only keys and state vote.
#[test]
fn a_gtk3_menu_with_no_title_is_placed_by_section() {
    let check = |on| ItemKind::Check { checked: Some(on) };
    let read = vec![Gtk3Menu {
        title: "Menu".into(),
        title_from_name: true,
        mnemonic: None,
        origin: MenuOrigin::Menu {
            owner: node("/b"),
            menu: node("/m"),
        },
        items: vec![
            it("Print…", "/1", ItemKind::Action, Some("<Control>p")),
            it("", "/s1", ItemKind::Separator, None),
            it("Continuous", "/2", check(true), None),
            it("Dual", "/3", check(false), None),
            it("", "/s2", ItemKind::Separator, None),
            it("Document Properties", "/4", ItemKind::Action, None),
        ],
    }];
    let (f, trace) = built(crate::resolve::gtk3::menus(&read, &["Menu".into()]));
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);
    let got: Vec<_> = trace
        .iter()
        .map(|p| (p.items[0].as_str(), p.target, p.reason))
        .collect();
    assert_eq!(
        got,
        [
            ("Print…", Target::Menu(Role::File), Reason::Majority),
            ("Continuous", Target::Menu(Role::View), Reason::Majority),
            // No action name to read a verb from: no signal, View.
            (
                "Document Properties",
                Target::Menu(Role::View),
                Reason::NoSignal
            ),
        ]
    );
    assert_eq!(find(&f, "Dual").provenance, "gtk3");
}
