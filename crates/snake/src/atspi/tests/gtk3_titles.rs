//! G1-13: the title rule for a menu button that shows a text label. GTK3
//! gives no locale-independent sign of a visible label (dumped headlessly:
//! no child, no Text interface, the same states and interfaces as an
//! icon-only button; only the name differs, and an icon-only button's
//! name is GTK's translated "Menu"). So the tooltip always comes first: a
//! labelled menu button with a tooltip, or one the app named itself, is
//! titled by its tooltip.

use super::gtk3_bars::win;
use super::gtk3_fake::*;
use crate::atspi::gtk3::{item_id, Gtk3MenuClient};
use crate::atspi::Limits;

#[tokio::test]
async fn a_labelled_menu_button_with_a_tooltip_is_titled_by_the_tooltip() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let (header, _) = t.window_bars(&frame);
    // (name, tooltip) as the probe read them: a label, a box holding a
    // label and an arrow, an accessible name set by the app, a label
    // without a tooltip.
    let shapes = [
        ("Open", "Open a recent file"),
        ("Sort", "Sort the list"),
        ("Hamburger", "Named Opts"),
        ("Plain", ""),
    ];
    let mut items = Vec::new();
    for (name, tip) in shapes {
        for popover in [true, false] {
            let button = t.item(&header, TOGGLE_BUTTON, name, ON, "");
            t.set_description(&button, tip);
            let label = format!("{name} {popover}");
            items.push(if popover {
                let pop = t.add(&frame, PANEL, "", ON);
                t.popup_for(&pop, &button);
                t.item(&pop, PUSH_BUTTON, &label, ON, "")
            } else {
                t.item(&button, MENU_ITEM, &label, ON, "x;;")
            });
        }
    }
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win()).await.unwrap();
    // And whether the title is the button's name (RB2-1: it may be GTK's
    // own "Menu"), only for the one with no tooltip.
    let mut got: Vec<(&str, &str, bool)> = snap
        .menus
        .iter()
        .map(|m| (m.items[0].label.as_str(), m.title.as_str(), m.title_from_name))
        .collect();
    got.sort();
    let want = [
        ("Hamburger false", "Named Opts", false),
        ("Hamburger true", "Named Opts", false),
        ("Open false", "Open a recent file", false),
        ("Open true", "Open a recent file", false),
        ("Plain false", "Plain", true),
        ("Plain true", "Plain", true),
        ("Sort false", "Sort the list", false),
        ("Sort true", "Sort the list", false),
    ];
    assert_eq!(got, want);
    for item in &items {
        c.click(&win(), &item_id(item)).await.unwrap();
    }
}
