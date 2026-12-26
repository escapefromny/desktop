//! G1: tree → menus (what counts as a menu, titles, items).

use super::gtk3_fake::*;
use super::gtk3_scene::{render, scene};
use crate::atspi::gtk3::{
    enabled_bits, item_id, parse_item_id, parse_key_binding, state, Gtk3Menu, Gtk3MenuClient,
    ItemKind, MenuOrigin,
};
use crate::atspi::{Limits, NodeRef, WindowInfo};

fn titles(menus: &[Gtk3Menu]) -> Vec<&str> {
    menus.iter().map(|m| m.title.as_str()).collect()
}

#[tokio::test]
async fn reads_popovers_and_menu_bar_and_ignores_widget_popovers() {
    let s = scene();
    let snap = s.client.menus(&s.win).await.unwrap();
    let stats = snap.read.clone().expect("first call reads");
    assert_eq!(titles(&snap.menus), vec!["Main Menu", "Tools", "File"]);
    assert_eq!(stats.popovers_ignored, 1, "the Search popover is a widget");
    assert_eq!(stats.menus_failed, 0);
    assert!(!stats.truncated);
    let main = &snap.menus[0];
    assert_eq!(
        render(&main.items),
        "Poke_p Gated Thing_g- Unlock Gated_u --- #Display Show Grid_g? \
         Mode A_a? Mode B_b? --- Zoom_z"
    );
    assert_eq!(
        main.origin,
        MenuOrigin::Popover {
            owner: s.main_btn.clone(),
            popover: s.main_pop.clone(),
            stack: Some(s.stack.clone()),
            page: s.page.clone(),
        }
    );
    assert_eq!(main.mnemonic, None);
    assert_eq!(main.items[5].node, s.grid);
    assert_eq!(main.items[5].kind, ItemKind::Check { checked: None });
    assert!(
        matches!(snap.menus[1].origin, MenuOrigin::Popover { ref popover, .. } if *popover == s.tools_pop)
    );
    assert_eq!(snap.menus[1].mnemonic, Some('t'));
    assert_eq!(render(&snap.menus[1].items), "Tool One_o Tool Two_t");
    // Nothing of the widget popover leaks into any menu.
    let all: Vec<_> = snap
        .menus
        .iter()
        .flat_map(|m| crate::atspi::gtk3::flatten(&m.items))
        .collect();
    assert!(all.iter().all(|i| i.label != "Go"));
    // The search popover is not entered beyond its first page read.
    assert_eq!(s.fake().count_on("relations", &s.search_pop), 1);
}

#[tokio::test]
async fn menu_bar_menus_have_nested_submenus_toggles_and_accels() {
    let s = scene();
    let snap = s.client.menus(&s.win).await.unwrap();
    let file = &snap.menus[2];
    assert_eq!(file.mnemonic, Some('f'));
    assert!(matches!(file.origin, MenuOrigin::MenuBar { ref menu, .. } if *menu == s.file));
    assert_eq!(
        render(&file.items),
        "New_n Open- --- Show Toolbar_tx Recent_r(Recent One_o)"
    );
    // GTK3 prints <Control>; snake keeps accelerators in GTK syntax with
    // <Primary> (`gtk_accel`), the form the extension parses.
    assert_eq!(file.items[0].accel.as_deref(), Some("<Primary>n"));
    assert_eq!(
        file.items[3].accel, None,
        "no accelerator field: none shown"
    );
    assert_eq!(file.items[0].node, s.new);
    assert_eq!(file.items[1].node, s.open);
    assert_eq!(
        file.items[1].mnemonic, None,
        "a disabled GtkMenuItem lists no action"
    );
    let ItemKind::Submenu(kids) = &file.items[4].kind else {
        panic!()
    };
    assert_eq!(kids[0].node, s.recent_one);
    assert_eq!(kids[0].accel.as_deref(), Some("<Primary><Shift>r"));
}

/// G1-12: GTK 3.24 names an icon-only menu button "Menu" and sets its
/// description from the tooltip (dumped headlessly): the tooltip titles
/// the menu. Without one, the name; an owner with neither (not a GTK3
/// shape) falls back to the popover's name.
#[tokio::test]
async fn popover_title_is_the_tooltip_then_the_name_then_the_popover_name() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let (header, _) = t.window_bars(&frame);
    let btn = t.item(&header, TOGGLE_BUTTON, "Menu", ON, "");
    t.set_description(&btn, "Main Menu (tooltip)");
    let pop = t.add(&frame, PANEL, "", ON);
    t.popup_for(&pop, &btn);
    t.item(&pop, PUSH_BUTTON, "About", ON, "<Alt>a");
    let btn2 = t.item(&header, TOGGLE_BUTTON, "", ON, "");
    let pop2 = t.add(&frame, PANEL, "Popover Name", ON);
    t.popup_for(&pop2, &btn2);
    t.item(&pop2, PUSH_BUTTON, "Help", ON, "");
    let btn3 = t.item(&header, TOGGLE_BUTTON, "", ON, "");
    let pop3 = t.add(&frame, PANEL, "", ON);
    t.popup_for(&pop3, &btn3);
    t.item(&pop3, PUSH_BUTTON, "Quit", ON, "");
    let btn4 = t.item(&header, TOGGLE_BUTTON, "Tools", ON, "");
    let pop4 = t.add(&frame, PANEL, "Popover Name", ON);
    t.popup_for(&pop4, &btn4);
    t.item(&pop4, PUSH_BUTTON, "Hammer", ON, "");
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win(5)).await.unwrap();
    assert_eq!(
        titles(&snap.menus),
        vec!["Main Menu (tooltip)", "Popover Name", "", "Tools"]
    );
    // A plain popover (no stack): its content is the page.
    assert!(
        matches!(snap.menus[0].origin, MenuOrigin::Popover { stack: None, ref page, .. } if *page == pop)
    );
}

fn win(pid: u32) -> WindowInfo {
    WindowInfo {
        window_id: 1,
        pid,
        app_id: String::new(),
        title: "W".into(),
    }
}

#[tokio::test]
async fn non_menu_panels_and_popovers_are_ignored() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let (header, content) = t.window_bars(&frame);
    // Window content that is all buttons is not a menu (no POPUP_FOR).
    t.item(&content, PUSH_BUTTON, "Save", ON, "");
    // Popover with an unnamed (icon) button: a widget popover.
    let b1 = t.item(&header, TOGGLE_BUTTON, "Zoom", ON, "");
    let p1 = t.add(&frame, PANEL, "", ON);
    t.popup_for(&p1, &b1);
    t.item(&p1, PUSH_BUTTON, "", ON, "");
    t.item(&p1, PUSH_BUTTON, "Fit", ON, "");
    // Popover with a list: a widget popover.
    let b2 = t.item(&header, TOGGLE_BUTTON, "Places", ON, "");
    let p2 = t.add(&frame, PANEL, "", ON);
    t.popup_for(&p2, &b2);
    t.item(&p2, PUSH_BUTTON, "Home", ON, "");
    t.add(&p2, LIST, "", ON);
    // Popover with only a label: no item.
    let b3 = t.item(&header, TOGGLE_BUTTON, "Info", ON, "");
    let p3 = t.add(&frame, PANEL, "", ON);
    t.popup_for(&p3, &b3);
    t.add(&p3, LABEL, "Hello", ON);
    // A relation other than POPUP_FOR does not make a popover.
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win(5)).await.unwrap();
    assert!(snap.menus.is_empty(), "{:?}", titles(&snap.menus));
    assert_eq!(snap.read.unwrap().popovers_ignored, 3);
}

/// A menu button's GtkMenu as GTK 3.24 lists it (items directly under the
/// button, G1-9): titled by the button's description (tooltip), else its
/// name. GTK names an icon-only menu button "Menu" (G1-12).
#[tokio::test]
async fn a_menu_buttons_gtk_menu_is_titled_by_the_button() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let (header, _) = t.window_bars(&frame);
    let btn = t.item(&header, TOGGLE_BUTTON, "Options", ON, "");
    t.add(&btn, TEAROFF_MENU_ITEM, "", ON);
    t.item(&btn, RADIO_MENU_ITEM, "Small", ON | state::CHECKED, "s;;");
    t.item(&btn, RADIO_MENU_ITEM, "Large", ON, "l;;");
    let icon = t.item(&header, TOGGLE_BUTTON, "Menu", ON, "");
    t.set_description(&icon, "View Options");
    t.item(&icon, MENU_ITEM, "Zoom", ON, "z;;");
    let blank = t.item(&header, TOGGLE_BUTTON, "Sort", ON, "");
    t.set_description(&blank, "  ");
    t.item(&blank, MENU_ITEM, "By Name", ON, "n;;");
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win(5)).await.unwrap();
    assert_eq!(titles(&snap.menus), vec!["Options", "View Options", "Sort"]);
    assert_eq!(render(&snap.menus[0].items), "Small_sx Large_lo");
    assert!(matches!(snap.menus[0].origin, MenuOrigin::Menu { ref owner, .. } if *owner == btn));
}

#[tokio::test]
async fn pruned_subtrees_are_not_entered_and_limits_truncate() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let table = t.add(&frame, TABLE, "", ON);
    let bar = t.add(&table, MENU_BAR, "", ON);
    t.item(&bar, MENU, "Hidden", ON, "");
    let filler = t.add(&frame, FILLER, "", ON);
    for _ in 0..10 {
        t.add(&filler, LABEL, "x", ON);
    }
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win(5)).await.unwrap();
    assert!(snap.menus.is_empty());
    assert_eq!(c.tree_for_tests().count_on("children", &table), 0);
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let filler = t.add(&frame, FILLER, "", ON);
    for _ in 0..10 {
        t.add(&filler, LABEL, "x", ON);
    }
    let limits = Limits {
        max_nodes: 5,
        ..Limits::default()
    };
    let c = Gtk3MenuClient::with_tree(t, limits);
    assert!(c.menus(&win(5)).await.unwrap().read.unwrap().truncated);
}

#[tokio::test]
async fn a_popover_left_on_a_submenu_page_is_skipped() {
    let s = scene();
    let t = s.fake();
    // The zoom page shows instead (as after an external navigation).
    t.set_children(&s.stack, vec![s.zoom_page.clone()]);
    let snap = s.client.menus(&s.win).await.unwrap();
    assert_eq!(titles(&snap.menus), vec!["Tools", "File"]);
    assert_eq!(snap.read.unwrap().popovers_navigated, 1);
}

#[tokio::test]
async fn separators_are_tidied() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let bar = t.add(&frame, MENU_BAR, "", ON);
    let m = t.item(&bar, MENU, "Edit", ON, "");
    t.add(&m, SEPARATOR, "", ON);
    t.item(&m, MENU_ITEM, "Cut", ON, "");
    t.add(&m, SEPARATOR, "", ON);
    t.add(&m, SEPARATOR, "", ON);
    t.item(&m, MENU_ITEM, "Paste", ON, "");
    t.add(&m, SEPARATOR, "", ON);
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win(5)).await.unwrap();
    assert_eq!(render(&snap.menus[0].items), "Cut --- Paste");
}

#[test]
fn key_bindings_ids_and_enabled_bits() {
    assert_eq!(parse_key_binding("<Alt>p"), (Some('p'), None));
    assert_eq!(parse_key_binding("<Alt>P"), (Some('p'), None));
    assert_eq!(parse_key_binding("n;<Alt>f:n;"), (Some('n'), None));
    assert_eq!(
        parse_key_binding("o;<Alt>f:o;<Control>o"),
        (Some('o'), Some("<Primary>o".to_string()))
    );
    assert_eq!(parse_key_binding("<Alt>f;<Alt>f;"), (Some('f'), None));
    assert_eq!(parse_key_binding(""), (None, None));
    assert_eq!(
        parse_key_binding(";;<Control>q"),
        (None, Some("<Primary>q".to_string()))
    );
    assert_eq!(parse_key_binding("<Alt>Return"), (None, None));
    let n = NodeRef::new(":1.1", "/org/a11y/atspi/accessible/33");
    assert_eq!(item_id(&n), "n:/org/a11y/atspi/accessible/33");
    assert_eq!(parse_item_id(&item_id(&n)), Some(n.path.as_str()));
    assert_eq!(parse_item_id("a:win.open"), None);
    assert_eq!(parse_item_id("n:relative"), None);
    assert!(enabled_bits(state::ENABLED | state::SENSITIVE));
    assert!(!enabled_bits(state::ENABLED));
    assert!(!enabled_bits(state::SENSITIVE));
}
