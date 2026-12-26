//! Which menus of a window are exported (F1), pure Rust: the app's main
//! menu (`primary` set), and the GtkMenuButtons that sit directly in one of
//! the window's bars. Never a popover that is not a menu button's (context menus, ones a
//! gesture opens), nor a menu button inside a popover, a dialog or search
//! UI, nor one in the window's content.
//!
//! A menu button sits *directly* in a bar when, going up from it through
//! its ancestors (popovers included: GTK parents a popover to the widget it
//! is attached to) to the window, the first ancestor that is not `Other` is
//! a `Bar`, and no ancestor above that bar is a `Popup` or `Search` either
//! (a header bar inside a popover is not the window's).
#![deny(unsafe_code)]

/// What an ancestor of a menu button is, for the rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A GtkPopover (GtkPopoverMenu included) or an AdwDialog: a surface of
    /// its own, not the window's chrome.
    Popup,
    /// Search UI: a GtkSearchBar or GtkSearchEntry, or a type whose name
    /// ends in `SearchBar` (Text Editor's EditorSearchBar), or a subclass
    /// of one of these. Not any type that merely has `Search` in its name
    /// (an app's `FooSearchWindow` or `SearchPage`).
    Search,
    /// One of the window's bars: GtkHeaderBar, AdwHeaderBar, GtkActionBar,
    /// or a top or bottom bar of an AdwToolbarView.
    Bar,
    Other,
}

/// The types that are bars, by GType name (a subclass counts).
const BARS: [&str; 3] = ["GtkHeaderBar", "AdwHeaderBar", "GtkActionBar"];
/// The types that are popups, by GType name (a subclass counts).
const POPUPS: [&str; 2] = ["GtkPopover", "AdwDialog"];
/// The types that are search UI, by GType name (a subclass counts), besides
/// the names ending in `SEARCH_BAR`.
const SEARCHES: [&str; 2] = ["GtkSearchBar", "GtkSearchEntry"];
const SEARCH_BAR: &str = "SearchBar";

/// The kind of a widget from the names of its type and that type's
/// ancestors (`hierarchy`, the widget's own type first), and whether it is
/// one of an AdwToolbarView's bars (its parent is an AdwToolbarView and it
/// has the `top-bar` or `bottom-bar` style class: libadwaita 1.x wraps
/// each side's bars in such a GtkRevealer, the content has neither).
pub(crate) fn classify<S: AsRef<str>>(hierarchy: &[S], toolbar_view_bar: bool) -> Kind {
    let has = |names: &[&str]| hierarchy.iter().any(|t| names.contains(&t.as_ref()));
    if has(&POPUPS) {
        Kind::Popup
    } else if has(&SEARCHES) || hierarchy.iter().any(|t| t.as_ref().ends_with(SEARCH_BAR)) {
        Kind::Search
    } else if toolbar_view_bar || has(&BARS) {
        Kind::Bar
    } else {
        Kind::Other
    }
}

/// Whether the style classes and parent type of a widget make it one of an
/// AdwToolbarView's bars (see `classify`).
pub(crate) fn is_toolbar_view_bar<S: AsRef<str>>(
    parent_hierarchy: &[S],
    top: bool,
    bottom: bool,
) -> bool {
    (top || bottom)
        && parent_hierarchy
            .iter()
            .any(|t| t.as_ref() == "AdwToolbarView")
}

/// Whether a menu button with ancestors `chain` (nearest first, up to the
/// window) sits directly in one of the window's bars.
pub(crate) fn in_bar(chain: &[Kind]) -> bool {
    let Some(i) = chain.iter().position(|k| *k != Kind::Other) else {
        return false;
    };
    chain[i] == Kind::Bar
        && !chain[i + 1..]
            .iter()
            .any(|k| matches!(k, Kind::Popup | Kind::Search))
}

/// Whether the menu button is a candidate for export: the primary menu
/// (`primary` set) anywhere but in a popup or in search UI below its
/// nearest bar (search UI above that bar does not refuse it), any other
/// only directly in a bar (the main-menu icon fallback included:
/// labels::is_main_menu_icon).
pub(crate) fn exported(primary: bool, chain: &[Kind]) -> bool {
    if primary {
        let bar = chain
            .iter()
            .position(|k| *k == Kind::Bar)
            .unwrap_or(chain.len());
        !chain.contains(&Kind::Popup) && !chain[..bar].contains(&Kind::Search)
    } else {
        in_bar(chain)
    }
}

/// The model a menu button shows (G1): its own `menu-model`, else, when
/// its popover is a GtkPopoverMenu (`popover_menu`: Some, with that
/// popover's model), the popover's (Yelp's primary button sets only a
/// popover). A popover of any other type (`popover_menu` None: custom
/// widgets, Yelp's Bookmarks) gives none.
pub(crate) fn button_model<T>(own: Option<T>, popover_menu: Option<Option<T>>) -> Option<T> {
    own.or(popover_menu.flatten())
}

/// Why `exported` refused a menu button with ancestors `chain`, for the
/// log: the nearest ancestor that rules it out, else that no bar holds it.
pub(crate) fn why_not(chain: &[Kind]) -> &'static str {
    match chain
        .iter()
        .find(|k| matches!(k, Kind::Popup | Kind::Search))
    {
        Some(Kind::Popup) => "in a popover or dialog",
        Some(_) => "in search UI",
        None => "not in a header bar or toolbar",
    }
}

#[cfg(test)]
#[path = "select_tests.rs"]
mod tests;
