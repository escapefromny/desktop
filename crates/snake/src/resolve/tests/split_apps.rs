//! B1-6 across the shapes of the installed GTK4 apps checked on devpc
//! (Files has its own fixture, `nautilus`): Text Editor, Settings, Image
//! Viewer (Loupe) and Document Viewer (Papers), each modelled on its real
//! `.ui` menus and where they are attached.

use super::split::{header, s, sections, shape};
use super::*;
use crate::menu::MenuRole;
use crate::resolve::harvested::Harvested;

#[test]
fn text_editor_primary_menu_by_item() {
    let primary = sections(
        "primary_menu_model",
        &[
            &[("_New Window", "app.new-window")],
            &[("_Save", "page.save"), ("Save _As…", "page.save-as")],
            &[
                ("_Find/Replace…", "page.begin-search"),
                ("_Print…", "page.print"),
            ],
            &[
                ("Fullscreen", "win.fullscreen"),
                ("Leave Fullscreen", "win.unfullscreen"),
            ],
            &[
                ("P_references", "win.show-preferences"),
                ("_Keyboard Shortcuts", "app.shortcuts"),
                ("A_bout Text Editor", "app.about"),
            ],
        ],
    );
    let tab = sections(
        "tab_menu",
        &[&[
            ("Close _Other Tabs", "win.close-other-pages"),
            ("_Close", "win.close-current-page"),
        ]],
    );
    let tab_view =
        "<object class=\"AdwTabView\"><property name=\"menu-model\">tab_menu</property></object>";
    let h = Harvested::from_draft(&draft(&ui(&format!(
        "{primary}{tab}{}{tab_view}",
        header(&["primary_menu_model"])
    ))));
    assert_eq!(
        shape(&h),
        [
            (
                "File".into(),
                Some(MenuRole::File),
                s(&["New Window", "—", "Save", "Save As…", "—", "Print…"])
            ),
            // Find/Replace has its own role, though its section's other
            // item is Print.
            ("Edit".into(), Some(MenuRole::Edit), s(&["Find/Replace…"])),
            (
                "View".into(),
                Some(MenuRole::View),
                s(&["Fullscreen", "Leave Fullscreen"])
            ),
            // Preferences has no role: its section's (Help) places it; the
            // frame then moves it, and About, to AppName.
            (
                "Help".into(),
                Some(MenuRole::Help),
                s(&["Preferences", "Keyboard Shortcuts", "About Text Editor"])
            ),
        ]
    );
    // The tab menu (AdwTabView's right click) is not taken.
    assert!(!format!("{:?}", h.menus).contains("close-other-pages"));
}

#[test]
fn settings_primary_menu_and_row_menus() {
    let primary = sections(
        "primary_menu",
        &[&[
            ("_Keyboard Shortcuts", "app.shortcuts"),
            ("_Help", "app.help"),
            ("_About Settings", "app.about"),
        ]],
    );
    // A menu button in a list row (cc-input-row.ui): not a bar.
    let row = format!(
        "{}<template class=\"CcInputRow\" parent=\"AdwActionRow\"><child><object class=\"GtkMenuButton\"><property name=\"menu-model\">popover_menu</property></object></child></template>",
        sections("popover_menu", &[&[("Remove", "row.remove")]])
    );
    let window = format!("{primary}{}", header(&["primary_menu"]));
    let h = Harvested::from_draft(&draft_of(&[("/w.ui", ui(&window)), ("/row.ui", ui(&row))]));
    assert_eq!(
        shape(&h),
        [(
            "Help".into(),
            Some(MenuRole::Help),
            s(&["Keyboard Shortcuts", "Help", "About Settings"])
        )]
    );
}

#[test]
fn loupe_items_with_no_role_go_to_an_untitled_menu() {
    let primary = sections(
        "primary_menu",
        &[
            &[("_New Window", "app.new-window"), ("_Open…", "win.open")],
            &[("_Open With…", "win.open-with"), ("_Print…", "win.print")],
            &[
                ("_Set as Background…", "win.set-background"),
                ("_Delete", "win.trash"),
            ],
            &[("_Help", "app.help"), ("_About Image Viewer", "win.about")],
        ],
    );
    // The image's right-click menu: a popover menu no button holds.
    let image = format!(
        "{}<object class=\"GtkPopoverMenu\"><property name=\"menu-model\">image_menu</property></object>",
        sections("image_menu", &[&[("_Copy", "win.copy-image"), ("_Delete", "win.trash")]])
    );
    let h = Harvested::from_draft(&draft(&ui(&format!(
        "{primary}{image}{}",
        header(&["primary_menu"])
    ))));
    assert_eq!(
        shape(&h),
        [
            (
                "File".into(),
                Some(MenuRole::File),
                s(&["New Window", "Open…", "—", "Open With…", "Print…"])
            ),
            (
                "Help".into(),
                Some(MenuRole::Help),
                s(&["Help", "About Image Viewer"])
            ),
            // A section with no role, in a menu of several roles: untitled,
            // placed by the frame (F2).
            (
                "".into(),
                Some(MenuRole::Untitled { primary: false }),
                s(&["Set as Background…", "Delete"])
            ),
        ]
    );
    assert!(!format!("{:?}", h.menus).contains("copy-image"));
}

#[test]
fn papers_bar_menus_each_once() {
    let app = sections(
        "app_menu",
        &[&[
            ("_Keyboard Shortcuts", "app.shortcuts"),
            ("_Help", "app.help"),
            ("_About", "app.about"),
        ]],
    );
    let sidebar = sections(
        "sidebar_menu",
        &[
            &[("Open…", "win.open")],
            &[("Ni_ght Mode", "win.night-mode")],
            &[
                ("_Keyboard Shortcuts", "app.shortcuts"),
                ("_Help", "app.help"),
                ("_About", "app.about"),
            ],
        ],
    );
    let document = sections(
        "document_menu",
        &[
            &[
                ("_Print…", "doc.print"),
                ("Fullscreen", "win.fullscreen"),
                ("Present as Slideshow", "win.presentation"),
            ],
            &[
                ("_Continuous", "doc.continuous"),
                ("_Dual", "doc.dual-page"),
            ],
            &[("_Save As…", "doc.save-as")],
        ],
    );
    let popup = sections(
        "view-popup-menu",
        &[&[("R_emove Annotation", "doc.remove-annot")]],
    );
    let start = format!("{app}{}", header(&["app_menu"]));
    let view = format!(
        "{sidebar}{document}{popup}{}",
        header(&["sidebar_menu", "document_menu"])
    );
    let h = Harvested::from_draft(&draft_of(&[
        ("/window.ui", ui(&start)),
        ("/document-view.ui", ui(&view)),
    ]));
    assert_eq!(
        shape(&h),
        [
            (
                "Help".into(),
                Some(MenuRole::Help),
                s(&["Keyboard Shortcuts", "Help", "About"])
            ),
            // The sidebar menu's Help, Shortcuts and About were shown by
            // the app menu already: left out, after placing.
            ("File".into(), Some(MenuRole::File), s(&["Open…"])),
            ("View".into(), Some(MenuRole::View), s(&["Night Mode"])),
            (
                "File".into(),
                Some(MenuRole::File),
                s(&["Print…", "—", "Save As…"])
            ),
            (
                "View".into(),
                Some(MenuRole::View),
                s(&["Fullscreen", "Present as Slideshow"])
            ),
            (
                "".into(),
                Some(MenuRole::Untitled { primary: false }),
                s(&["Continuous", "Dual"])
            ),
        ]
    );
    assert!(!format!("{:?}", h.menus).contains("remove-annot"));
}
