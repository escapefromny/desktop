//! Step 4: L1 placed with the live list plus the harvest's known actions
//! (SKL-r2: Print greys out instead of flipping), and when step 4 applies.

use super::*;
use crate::menu::avail::choose;
use crate::resolve::avail::Sources;
use crate::resolve::harvested::Harvested;
use crate::resolve::{harvest_applies, layout_menus, pick, Step};

/// A Papers-like app: its main menu has About only; Print is `doc.print`
/// in a document menu; its shortcuts title Print with Ctrl+P.
fn papers() -> Harvested {
    let body = format!(
        "{}{}<object class=\"AdwShortcutsItem\"><property name=\"title\">Print</property>\
         <property name=\"accelerator\">&lt;ctrl&gt;p</property></object>",
        menu("app_menu", &[("_About Papers", "app.about")]),
        menu("document_menu", &[("_Print…", "doc.print"), ("Fullscreen", "win.fullscreen")]),
    );
    Harvested::from_draft(&draft(&ui(&body)))
}

fn print(layout: &[Item]) -> Item {
    layout.iter().flat_map(|m| &m.children).find(|i| i.label == "Print…").cloned().expect("Print placed")
}

#[test]
fn a_known_action_keeps_its_item_and_greys_it_out_when_absent() {
    let h = papers();
    // With a document: listed, run by the action.
    let doc = names(&["win.open", "doc.print", "win.fullscreen"]);
    let with_doc = print(&layout_menus(Some(&h), Some(&doc)));
    assert_eq!(with_doc.sources[0], atspi("doc.print"));
    let live = Sources { atspi: Some(doc), ..Sources::default() };
    assert_eq!(choose(&with_doc, &live), (Some(&with_doc.sources[0]), true));
    // Without one: the same item, run by the same action, disabled. Before
    // M1b passed the known actions it became a keystroke-only Print.
    let bare = names(&["win.open", "win.fullscreen"]);
    let without = print(&layout_menus(Some(&h), Some(&bare)));
    assert_eq!(without.sources, with_doc.sources);
    let live = Sources { atspi: Some(bare), ..Sources::default() };
    assert_eq!(choose(&without, &live), (Some(&without.sources[0]), false));
}

#[test]
fn without_the_harvest_print_is_keystroke_only() {
    // What the known actions change: the shortcut title alone places a
    // keystroke item.
    let mut h = papers();
    h.known.clear();
    let only_keys = print(&layout_menus(Some(&h), Some(&names(&["win.open"]))));
    assert_eq!(only_keys.sources, [keys("<Primary>p")]);
}

#[test]
fn harvested_main_menus_are_placed_and_not_duplicated() {
    let body = menu("primary_menu", &[("_Open…", "win.open"), ("_Save", "page.save"), ("_About", "app.about")]);
    let h = Harvested::from_draft(&draft(&ui(&body)));
    let live = names(&["win.open", "page.save", "page.print"]);
    let layout = layout_menus(Some(&h), Some(&live));
    let placed: Vec<String> = layout.iter().flat_map(|m| labels(&m.children)).collect();
    // L1 adds Print; Open and Save are the app's own.
    assert_eq!(placed, ["Print…"]);
    let f = framed(h.menus.clone(), layout);
    assert_eq!(find(&f, "Open…").sources, [gtk("win.open"), atspi("win.open")]);
    assert_eq!(find(&f, "Print…").sources[0], atspi("page.print"));
    assert_eq!(f.menu("k:app").unwrap().items[0].label, "About");
}

#[test]
fn harvest_applies_with_a_main_menu_or_a_placed_listed_action() {
    let with_menu = Harvested::from_draft(&draft(&ui(&menu("primary_menu", &[("_Open", "win.open")]))));
    assert!(harvest_applies(Some(&with_menu), None));
    let no_menu = papers_without_main();
    assert!(!harvest_applies(Some(&no_menu), None));
    assert!(!harvest_applies(None, None));
    assert!(!harvest_applies(None, Some(&names(&[]))));
    // Listed actions the table places make a GTK4 window...
    assert!(harvest_applies(None, Some(&names(&["page.save", "win.ping"]))));
    // ...ones it does not, or denies, do not.
    assert!(!harvest_applies(None, Some(&names(&["win.ping", "app.kill", "win.delete"]))));
}

fn papers_without_main() -> Harvested {
    let mut h = papers();
    h.menus.clear();
    h
}

#[test]
fn layout_without_any_input_is_empty() {
    assert!(layout_menus(None, None).is_empty());
    assert!(layout_menus(None, Some(&BTreeSet::new())).is_empty());
}

#[test]
fn unread_actions_still_place_known_commands_run_by_their_keystrokes() {
    let h = papers();
    let layout = layout_menus(Some(&h), None);
    let p = print(&layout);
    // The action could not be checked: the keystroke runs it.
    let unread = Sources::default();
    assert_eq!(choose(&p, &unread), (Some(&keys("<Primary>p")), true));
    let _ = Kind::Item;
}

#[test]
fn steps_3_to_5_are_picked_in_order() {
    // What a late focus read is checked against too (M1b-3).
    let gtk3 = [Item::submenu("File", vec![Item::item("Open")])];
    let with_menu = papers();
    let listed = names(&["page.begin-search"]);
    assert_eq!(pick(&gtk3, Some(&with_menu), Some(&listed)), Step::Gtk3);
    assert_eq!(pick(&[], Some(&with_menu), None), Step::Harvest);
    assert_eq!(pick(&[], None, Some(&listed)), Step::Harvest);
    assert_eq!(pick(&[], None, None), Step::Standard);
    assert_eq!(pick(&[], None, Some(&names(&["foo.bar"]))), Step::Standard);
}
