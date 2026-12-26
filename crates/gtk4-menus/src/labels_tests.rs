use super::*;

fn names(
    desktop: Option<&str>,
    appname: Option<&str>,
    prg: Option<&str>,
    id: Option<&str>,
) -> AppNames {
    AppNames {
        desktop_name: desktop.map(Into::into),
        application_name: appname.map(Into::into),
        prgname: prg.map(Into::into),
        app_id: id.map(Into::into),
    }
}

#[test]
fn desktop_name_wins() {
    let n = names(
        Some("Text Editor"),
        Some("gnome-text-editor"),
        Some("gnome-text-editor"),
        Some("org.gnome.TextEditor"),
    );
    assert_eq!(app_label(&n), "Text Editor");
}

#[test]
fn application_name_set_by_the_app_is_used_without_a_desktop_file() {
    let n = names(
        None,
        Some("Menus Fixture"),
        Some("gjs"),
        Some("com.escapefromny.Gtk4MenusFixture"),
    );
    assert_eq!(app_label(&n), "Menus Fixture");
}

#[test]
fn application_name_equal_to_prgname_is_glibs_fallback_and_loses_to_the_id() {
    let n = names(
        None,
        Some("gnome-calculator"),
        Some("gnome-calculator"),
        Some("org.gnome.Calculator"),
    );
    assert_eq!(app_label(&n), "Calculator");
    let n = names(
        None,
        Some("gnome-text-editor"),
        Some("gnome-text-editor"),
        Some("org.gnome.TextEditor"),
    );
    assert_eq!(app_label(&n), "Text Editor");
}

#[test]
fn blank_values_are_skipped() {
    let n = names(Some("  "), Some(""), Some("prg"), Some("org.x.NiceApp"));
    assert_eq!(app_label(&n), "Nice App");
}

#[test]
fn prgname_only_when_nothing_better() {
    assert_eq!(
        app_label(&names(None, None, Some("myprog"), None)),
        "myprog"
    );
    assert_eq!(
        app_label(&names(None, Some("myprog"), Some("myprog"), None)),
        "myprog"
    );
    assert_eq!(app_label(&names(None, None, None, None)), "Application");
}

#[test]
fn id_labels() {
    assert_eq!(
        id_label("org.gnome.TextEditor").as_deref(),
        Some("Text Editor")
    );
    assert_eq!(id_label("org.gnome.Nautilus").as_deref(), Some("Nautilus"));
    assert_eq!(id_label("com.x.foo_bar").as_deref(), Some("Foo bar"));
    assert_eq!(id_label("com.x.my-app").as_deref(), Some("My app"));
    assert_eq!(id_label("io.github.App2Go").as_deref(), Some("App2 Go"));
    assert_eq!(id_label("org.gnome.GTKDemo").as_deref(), Some("GTKDemo"));
    assert_eq!(id_label("single").as_deref(), Some("Single"));
    assert_eq!(id_label("org.x.").as_deref(), None);
    assert_eq!(id_label("").as_deref(), None);
}

#[test]
fn button_label_is_the_label_then_the_tooltip_never_the_icon() {
    assert_eq!(button_label("Basic", "Mode").as_deref(), Some("Basic"));
    assert_eq!(button_label("", "Main Menu").as_deref(), Some("Main Menu"));
    assert_eq!(button_label(" Arrange ", "").as_deref(), Some("Arrange"));
    assert_eq!(button_label("\t", " Tip ").as_deref(), Some("Tip"));
    // Nothing real: untitled (RA2-2: an icon such as
    // view-sort-descending-symbolic names nothing).
    assert_eq!(button_label("", ""), None);
    assert_eq!(button_label("  ", "\t"), None);
}

#[test]
fn a_split_buttons_menu_takes_the_split_buttons_label_then_tooltip() {
    let own = ("", "More Options");
    assert_eq!(
        menu_button_label(own, Some(("Split", "Tip"))).as_deref(),
        Some("Split")
    );
    assert_eq!(
        menu_button_label(own, Some((" ", "Tip"))).as_deref(),
        Some("Tip")
    );
    // Never the dropdown's own (libadwaita's default) tooltip.
    assert_eq!(menu_button_label(own, Some(("", ""))), None);
    assert_eq!(menu_button_label(("Own", "x"), Some(("", ""))), None);
    // Not a split button's: the button's own.
    assert_eq!(
        menu_button_label(own, None).as_deref(),
        Some("More Options")
    );
    assert_eq!(menu_button_label(("", ""), None), None);
}

#[test]
fn finish_makes_labels_unique_and_never_invents_one() {
    let got = finish(vec![
        Some("Text Editor".into()),
        None,
        Some("More".into()),
        Some("More".into()),
        None,
        Some("More".into()),
    ]);
    assert_eq!(
        got,
        [
            Some("Text Editor".to_string()),
            None,
            Some("More".into()),
            Some("More 2".into()),
            None,
            Some("More 3".into())
        ]
    );
    assert_eq!(finish(vec![]), Vec::<Option<String>>::new());
    assert_eq!(finish(vec![None, None]), [None, None]);
    // A real label that looks like a numbered one still ends unique.
    assert_eq!(
        finish(vec![
            Some("More 2".into()),
            Some("More".into()),
            Some("More".into())
        ]),
        [
            Some("More 2".to_string()),
            Some("More".into()),
            Some("More 3".into())
        ]
    );
}

#[test]
fn dedupe_keeps_the_first_of_each_group() {
    assert_eq!(dedupe(&[1, 2, 1, 3, 2, 1], |a, b| a == b), [0, 1, 3]);
    assert_eq!(dedupe::<i32>(&[], |a, b| a == b), Vec::<usize>::new());
    assert_eq!(dedupe(&[5, 5, 5], |a, b| a == b), [0]);
    // Any notion of sameness: here, equal modulo 10.
    assert_eq!(dedupe(&[1, 11, 2, 21], |a, b| a % 10 == b % 10), [0, 2]);
}

#[test]
fn the_hig_main_menu_icon() {
    assert!(is_main_menu_icon("open-menu-symbolic"));
    assert!(is_main_menu_icon("open-menu"));
    assert!(is_main_menu_icon(" open-menu-symbolic "));
    assert!(!is_main_menu_icon("open-menu-extra-symbolic"));
    assert!(!is_main_menu_icon("view-more-symbolic"));
    assert!(!is_main_menu_icon(""));
}

#[test]
fn the_app_role_goes_to_the_primary_first_then_the_icon() {
    // RA2-1: the icon one comes first in widget order, the primary wins.
    assert_eq!(app_role(&[(false, true), (true, false)]), Some(1));
    assert_eq!(
        app_role(&[(false, false), (true, true), (true, false)]),
        Some(1)
    );
    // No primary: the first with the icon (Text Editor 50).
    assert_eq!(
        app_role(&[(false, false), (false, true), (false, true)]),
        Some(1)
    );
    assert_eq!(app_role(&[(false, false), (false, false)]), None);
    assert_eq!(app_role(&[]), None);
}
