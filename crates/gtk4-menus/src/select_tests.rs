use super::Kind::*;
use super::*;

#[test]
fn classify_by_type_hierarchy() {
    let k = |h: &[&str]| classify(h, false);
    assert_eq!(k(&["GtkHeaderBar", "GtkWidget"]), Bar);
    assert_eq!(k(&["AdwHeaderBar", "GtkWidget"]), Bar);
    assert_eq!(k(&["GtkActionBar", "GtkWidget"]), Bar);
    // A subclass of a bar is a bar.
    assert_eq!(k(&["MyAppHeader", "AdwHeaderBar", "GtkWidget"]), Bar);
    assert_eq!(k(&["GtkPopover", "GtkWidget"]), Popup);
    assert_eq!(k(&["GtkPopoverMenu", "GtkPopover", "GtkWidget"]), Popup);
    assert_eq!(
        k(&["NautilusSearchPopover", "GtkPopover", "GtkWidget"]),
        Popup
    );
    assert_eq!(
        k(&["AdwPreferencesDialog", "AdwDialog", "GtkWidget"]),
        Popup
    );
    assert_eq!(k(&["GtkSearchBar", "GtkWidget"]), Search);
    assert_eq!(k(&["GtkSearchEntry", "GtkWidget"]), Search);
    assert_eq!(k(&["EditorSearchBar", "GtkWidget"]), Search);
    assert_eq!(k(&["FindBar", "GtkSearchBar", "GtkWidget"]), Search);
    assert_eq!(k(&["GtkBox", "GtkWidget"]), Other);
    assert_eq!(k(&["GtkPopoverMenuBar", "GtkWidget"]), Other);
    assert_eq!(k(&["GtkRevealer", "GtkWidget"]), Other);
    assert_eq!(k(&[]), Other);
    // Names that only resemble the rule's are not it.
    assert_eq!(k(&["GtkHeaderBarish", "GtkWidget"]), Other);
    assert_eq!(k(&["Researcher", "GtkWidget"]), Other);
}

#[test]
fn classify_precedence_popup_then_search_then_bar() {
    // A search popover is a popup; a search bar that is also a header bar
    // is search.
    assert_eq!(classify(&["SearchPopover", "GtkPopover"], false), Popup);
    assert_eq!(classify(&["FindSearchBar", "GtkHeaderBar"], false), Search);
    assert_eq!(classify(&["GtkPopover"], true), Popup);
    assert_eq!(classify(&["GtkRevealer", "GtkWidget"], true), Bar);
}

#[test]
fn toolbar_view_bars_by_parent_and_style_class() {
    let tv = ["AdwToolbarView", "GtkWidget"];
    assert!(is_toolbar_view_bar(&tv, true, false));
    assert!(is_toolbar_view_bar(&tv, false, true));
    assert!(is_toolbar_view_bar(
        &["MyView", "AdwToolbarView"],
        true,
        false
    ));
    // The content (no such class), or the class elsewhere, is not a bar.
    assert!(!is_toolbar_view_bar(&tv, false, false));
    assert!(!is_toolbar_view_bar(&["GtkBox", "GtkWidget"], true, true));
    assert!(!is_toolbar_view_bar::<&str>(&[], true, true));
}

#[test]
fn directly_in_a_bar() {
    // Header bar > box > button; and up to the window through others.
    assert!(in_bar(&[Other, Bar, Other, Other]));
    assert!(in_bar(&[Bar]));
    // Several bars (a header bar in a toolbar view's top bar).
    assert!(in_bar(&[Other, Bar, Other, Bar, Other]));
}

#[test]
fn not_in_a_bar() {
    // In the content: no bar at all.
    assert!(!in_bar(&[Other, Other]));
    assert!(!in_bar(&[]));
    // In a popover attached in a header bar (Nautilus' search popover).
    assert!(!in_bar(&[Other, Popup, Other, Bar, Other]));
    // In another menu button's popover in a header bar.
    assert!(!in_bar(&[Popup, Other, Bar]));
    // In search UI inside a header bar.
    assert!(!in_bar(&[Other, Search, Bar]));
    // A header bar that is itself in a popover, a dialog or search UI.
    assert!(!in_bar(&[Other, Bar, Popup, Other, Bar]));
    assert!(!in_bar(&[Bar, Other, Search]));
    // A search bar in the content.
    assert!(!in_bar(&[Other, Search, Other]));
}

#[test]
fn the_primary_menu_anywhere_but_in_a_popup_or_search() {
    assert!(exported(true, &[Other, Bar, Other]));
    assert!(exported(true, &[Other, Other]));
    assert!(exported(true, &[]));
    assert!(!exported(true, &[Other, Popup, Bar]));
    assert!(!exported(true, &[Search, Other]));
    // Any other menu button: only directly in a bar.
    assert!(exported(false, &[Other, Bar]));
    assert!(!exported(false, &[Other, Other]));
    assert!(!exported(false, &[Popup, Bar]));
    // RA2-1: a non-primary button in the content (the main-menu icon
    // fallback included) is not exported.
    assert!(!exported(false, &[Other, Other, Other]));
}

#[test]
fn why_not_names_the_nearest_reason() {
    assert_eq!(why_not(&[Other, Popup, Bar]), "in a popover or dialog");
    assert_eq!(why_not(&[Search, Popup, Bar]), "in search UI");
    assert_eq!(why_not(&[Other, Popup, Search]), "in a popover or dialog");
    assert_eq!(why_not(&[Other, Other]), "not in a header bar or toolbar");
    assert_eq!(why_not(&[]), "not in a header bar or toolbar");
}

#[test]
fn search_is_search_bars_and_entries_only() {
    // RA2-4: a container whose type name merely has `Search` in it is not
    // search UI, wherever it is.
    let k = |h: &[&str]| classify(h, false);
    assert_eq!(
        k(&["FooSearchWindow", "AdwApplicationWindow", "GtkWindow"]),
        Other
    );
    assert_eq!(k(&["SearchPage", "AdwBin", "GtkWidget"]), Other);
    assert_eq!(k(&["FilesSearchPage", "AdwBin", "GtkWidget"]), Other);
    assert_eq!(k(&["SearchHeader", "GtkHeaderBar", "GtkWidget"]), Bar);
    assert_eq!(k(&["EditorSearchBarish", "GtkWidget"]), Other);
    // A subclass of one, or of an app's *SearchBar, still is.
    assert_eq!(k(&["MyEntry", "GtkSearchEntry", "GtkWidget"]), Search);
    assert_eq!(k(&["MyBar", "EditorSearchBar", "GtkWidget"]), Search);
}

#[test]
fn search_above_the_nearest_bar_does_not_veto_the_primary_menu() {
    assert!(exported(true, &[Other, Bar, Other, Search]));
    assert!(exported(true, &[Bar, Search, Bar]));
    // Search between the primary and its bar, or with no bar: refused.
    assert!(!exported(true, &[Other, Search, Bar]));
    assert!(!exported(true, &[Search, Other]));
    // A popup anywhere still refuses it.
    assert!(!exported(true, &[Other, Bar, Popup]));
}

#[test]
fn button_model_own_then_popover_menu_then_none() {
    // Its own menu-model wins (GTK's own popover for it shows the same).
    assert_eq!(button_model(Some(1), Some(Some(2))), Some(1));
    assert_eq!(button_model(Some(1), Some(None)), Some(1));
    assert_eq!(button_model(Some(1), None), Some(1));
    // No menu-model: a GtkPopoverMenu's model (Yelp's primary button).
    assert_eq!(button_model(None, Some(Some(2))), Some(2));
    // A GtkPopoverMenu without a model, a popover of another type
    // (custom widgets) or no popover at all: nothing.
    assert_eq!(button_model::<i32>(None, Some(None)), None);
    assert_eq!(button_model::<i32>(None, None), None);
}
