//! A primary menu's submenus and `split` (R4-2, R4-3).
//!
//! - Rule 1 covers every item of a primary menu, at any depth: an
//!   app-level command nested in one of its submenus goes to the frame's
//!   place for it, even when `split` gives that submenu a role (a Help
//!   submenu holding Help and About). Titled menus are unchanged.
//! - A submenu served lazily has no menu to give: `split` never hoists
//!   one as a menu of its own (a menubar folded into the module's primary
//!   menu), so it stays an entry, placed with its section.

use super::primary_fixtures::{app_items, frame_of, menu_labels, shape, v};
use super::primary_submenus::{leaf, module, separator, submenu};
use super::*;
use crate::menu::MenuRole;
use crate::resolve::harvested::Harvested;

/// The harvest of a window whose primary menu button shows `body`
/// (`<menu id="primary_menu">`'s content); `primary` false: a plain menu
/// button.
fn harvest(body: &str, primary: bool) -> Vec<Item> {
    let button = format!("<child type=\"end\"><object class=\"GtkMenuButton\"><property name=\"menu-model\">primary_menu</property><property name=\"primary\">{primary}</property></object></child>");
    let d = draft(&ui(&format!("<menu id=\"primary_menu\">{body}</menu><template class=\"W\" parent=\"AdwApplicationWindow\"><child><object class=\"AdwHeaderBar\">{button}</object></child></template>")));
    assert_eq!(d.menus.iter().any(|m| m.primary), primary, "{:?}", d.menus);
    Harvested::from_draft(&d).menus
}

fn item(label: &str, action: &str) -> String {
    format!("<item><attribute name=\"label\">{label}</attribute><attribute name=\"action\">{action}</attribute></item>")
}

fn sub(label: &str, items: &str) -> String {
    format!("<submenu><attribute name=\"label\">{label}</attribute>{items}</submenu>")
}

/// Every label anywhere in the frame, submenus' children too.
fn all_labels(f: &Frame) -> Vec<String> {
    fn walk(items: &[Item], out: &mut Vec<String>) {
        for i in items {
            out.push(i.label.clone());
            walk(&i.children, out);
        }
    }
    let mut out = vec![];
    for m in &f.menus {
        walk(&m.items, &mut out);
    }
    out
}

fn count(f: &Frame, label: &str) -> usize {
    all_labels(f).iter().filter(|l| *l == label).count()
}

/// The reviewer's probe: [New Window] [Help ▸ [Help, About Foo]].
fn probe_harvest() -> Vec<Item> {
    let help = sub("Help", &(item("Help", "app.help") + &item("About Foo", "app.about")));
    harvest(&format!("<section>{}</section><section>{help}</section>", item("New Window", "app.new-window")), true)
}

/// The same menu from the module, its submenu's children read.
fn probe_module() -> Vec<Item> {
    let help = submenu("Help", "", vec![leaf("Help", "app.help"), leaf("About Foo", "app.about")]);
    module("Foo", "app", vec![leaf("New Window", "app.new-window"), separator(), help])
}

#[test]
fn app_level_commands_nested_in_a_primary_menu_go_to_their_places() {
    let harvest = frame_of("Foo", probe_harvest());
    let module = frame_of("Foo", probe_module());
    for (source, f) in [("harvest", &harvest), ("module", &module)] {
        assert_eq!(app_items(f), ["About Foo"], "{source}");
        assert_eq!(menu_labels(f, "help"), v(&["Help"]), "{source}");
        // One Help (the app's, in the frame's place), no Help submenu.
        assert_eq!(count(f, "Help"), 1, "{source}: {:?}", all_labels(f));
        assert_eq!(count(f, "About Foo"), 1, "{source}");
        assert_eq!(menu_labels(f, "file"), v(&["New Window", "—", "Close Window"]), "{source}");
    }
    assert_eq!(shape(&module), shape(&harvest));
}

#[test]
fn a_submenu_keeps_what_rule_1_leaves_of_it() {
    // About and Keyboard Shortcuts leave Tools, two levels down too;
    // Frob and the win-scoped About (not app-level, RB2-3) stay.
    let deep = sub("Deep", &(item("Keyboard Shortcuts", "win.show-help-overlay") + &item("Twiddle", "win.twiddle")));
    let tools = sub("Tools", &(item("Frob", "win.frob") + &item("About Foo", "app.about") + &item("About Doc", "win.about") + &deep));
    let menus = harvest(&format!("<section>{}</section><section>{tools}</section>", item("Print…", "win.print")), true);
    let f = frame_of("Foo", menus);
    assert_eq!(app_items(&f), ["About Foo"]);
    assert_eq!(menu_labels(&f, "help"), v(&["Keyboard Shortcuts", "Help"]));
    let tools = f.menus.iter().flat_map(|m| &m.items).find(|i| i.label == "Tools").expect("Tools stays");
    assert_eq!(labels(&tools.children), ["Frob", "About Doc", "Deep"]);
    assert_eq!(labels(&tools.children[2].children), ["Twiddle"]);
    assert_eq!((count(&f, "About Foo"), count(&f, "Keyboard Shortcuts")), (1, 1));
}

#[test]
fn a_nested_copy_of_a_command_the_menu_shows_goes() {
    // The direct About wins (the first among equals); the nested one, the
    // same action, is a duplicate.
    let help = sub("More", &(item("Help", "app.help") + &item("About Again", "app.about")));
    let body = format!("<section>{}{}</section><section>{help}</section>", item("Print…", "win.print"), item("About Foo", "app.about"));
    let f = frame_of("Foo", harvest(&body, true));
    assert_eq!(app_items(&f), ["About Foo"]);
    assert_eq!((count(&f, "About Again"), count(&f, "More"), count(&f, "Help")), (0, 0, 1));
    // Another About action, all in one untitled menu: the direct one
    // still comes first, and the nested one is left out (rule 1).
    let more = sub("More", &(item("Twiddle", "win.twiddle") + &item("About Again", "app.show-about")));
    let body = format!("<section>{}{}</section><section>{more}</section>", item("Frob", "win.frob"), item("About Foo", "app.about"));
    let f = frame_of("Foo", harvest(&body, true));
    assert_eq!(app_items(&f), ["About Foo"]);
    assert_eq!((count(&f, "About Again"), count(&f, "More"), count(&f, "Twiddle")), (0, 1, 1));
}

#[test]
fn a_harvested_menu_bars_empty_submenu_is_hoisted_as_before() {
    // Only a lazily served submenu (an id, no children) stays an entry;
    // the harvest's never are, and an empty one is hoisted as before (a
    // menu with nothing in it, which the frame skips).
    let out = crate::resolve::split::split(vec![Item::submenu("File", vec![Item::item("Open")]), Item::submenu("Tools", vec![])], true, "x");
    assert_eq!(out.iter().map(|m| (m.label.as_str(), m.role)).collect::<Vec<_>>(), [("File", None), ("Tools", None)]);
}

#[test]
fn lifted_commands_do_not_steer_the_section_they_left() {
    // Help leaves Tools for a section of its own: Frob and Tools are
    // what is left of theirs, with no role (no votes: View), not the
    // Help menu's by the lifted Help.
    let tools = sub("Tools", &(item("Twiddle", "win.twiddle") + &item("Help", "app.help")));
    let body = format!("<section>{}</section><section>{}{tools}</section>", item("Print…", "win.print"), item("Frob", "win.frob"));
    let tools = submenu("Tools", "", vec![leaf("Twiddle", "win.twiddle"), leaf("Help", "app.help")]);
    let module = module("Foo", "app", vec![leaf("Print…", "win.print"), separator(), leaf("Frob", "win.frob"), tools]);
    for (source, menus) in [("harvest", harvest(&body, true)), ("module", module)] {
        let f = frame_of("Foo", menus);
        assert_eq!(menu_labels(&f, "help"), v(&["Help"]), "{source}");
        assert_eq!(menu_labels(&f, "view"), v(&["Frob", "Tools", "—", "[fullscreen]"]), "{source}");
    }
}

#[test]
fn a_titled_menus_nested_commands_stay_put() {
    // Not the primary menu: split's buckets as before; dedupe sees direct
    // children only, so the nested About stays in its submenu.
    let help = sub("Help", &(item("Help", "app.help") + &item("About Foo", "app.about")));
    let menus = harvest(&format!("<section>{}</section><section>{help}</section>", item("New Window", "app.new-window")), false);
    let help_menu = menus.iter().find(|m| m.role == Some(MenuRole::Help)).expect("a Help menu");
    assert_eq!(labels(&help_menu.children), ["Help"]);
    assert_eq!(labels(&help_menu.children[0].children), ["Help", "About Foo"]);
    let f = frame_of("Foo", menus);
    assert!(app_items(&f).is_empty(), "{:?}", app_items(&f));
}

#[test]
fn a_primary_menu_of_submenus_with_items_is_still_a_menu_bar() {
    // Each submenu its own menu, as before (B1-6): About is a direct
    // child of the Help menu, and dedupe takes it.
    let body = sub("File", &item("Open", "win.open")) + &sub("Help", &(item("Help", "app.help") + &item("About Foo", "app.about")));
    let menus = harvest(&body, true);
    assert_eq!(menus.iter().map(|m| m.label.as_str()).collect::<Vec<_>>(), ["File", "Help"]);
    let f = frame_of("Foo", menus);
    assert_eq!(app_items(&f), ["About Foo"]);
    assert_eq!(menu_labels(&f, "help"), v(&["Help"]));
}

#[test]
fn the_modules_primary_menu_of_lazy_submenus_keeps_them() {
    // The module's menubar folded into its primary menu: the submenus'
    // children are not read on focus, so none is hoisted as a menu of
    // its own (it would have nothing in it); they stay entries of the
    // primary menu, and their sections are placed by vote (none: View).
    for (children, view) in [
        (vec![submenu("View", "g:7", vec![]), submenu("Tools", "g:8", vec![])], v(&["View", "Tools", "—", "[fullscreen]"])),
        (vec![submenu("View", "g:7", vec![]), separator(), submenu("Tools", "g:8", vec![])], v(&["View", "—", "Tools", "—", "[fullscreen]"])),
    ] {
        let menus = module("Foo", "app", children);
        assert_eq!(menus.len(), 1, "{menus:?}");
        assert_eq!(menus[0].role, Some(MenuRole::Untitled { primary: true }));
        let f = frame_of("Foo", menus);
        assert_eq!(menu_labels(&f, "view"), view);
        assert_eq!((count(&f, "View"), count(&f, "Tools")), (1, 1));
    }
    // One with its children read is hoisted as before; the lazy one stays.
    let menus = module("Foo", "app", vec![submenu("View", "", vec![leaf("Zoom In", "win.zoom-in")]), submenu("Tools", "g:8", vec![])]);
    let f = frame_of("Foo", menus);
    assert_eq!(menu_labels(&f, "view"), v(&["Zoom In", "—", "Tools", "—", "[fullscreen]"]));
}

#[test]
fn the_harvested_primary_menu_of_submenus_is_hoisted() {
    // The same menu from the harvest, children read: each submenu is a
    // menu, placed by its actions, then its label (B1-6). The module's
    // lazy copy cannot be: its actions are unread, and a frame menu is
    // built from items.
    let body = sub("View", &(item("Zoom In", "win.zoom-in") + &item("Zoom Out", "win.zoom-out"))) + &sub("Tools", &item("Frob", "win.frob"));
    let f = frame_of("Foo", harvest(&body, true));
    assert_eq!(menu_labels(&f, "view"), v(&["Zoom In", "Zoom Out", "—", "[fullscreen]"]));
    assert_eq!(menu_labels(&f, "other:0"), v(&["Frob"]));
}
