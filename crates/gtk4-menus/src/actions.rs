//! Where a menu item's action goes in the exported copy, pure Rust.
//!
//! Over D-Bus GTK exports only the application's actions (`app.*`) and the
//! GtkApplicationWindow's own (`win.*`). A menu that names any other action
//! (a widget-class action such as `page.save`, an action group inserted on
//! a widget such as `search-options.*`, or an `app.`/`win.` name neither
//! has) gets a proxy: `win.efny.<action>`, a GSimpleAction on the window
//! that activates the original from the widget that owns the menu.
#![deny(unsafe_code)]

/// The window-group name prefix of the proxies.
pub(crate) const PROXY_PREFIX: &str = "efny.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Route {
    /// Reachable as it is.
    Direct,
    /// Through the proxy with this name in the window's group
    /// (`efny.<action>`; exported as `win.efny.<action>`).
    Proxy(String),
    /// Not a valid action name: the copy leaves the item without an action.
    Invalid,
}

/// Whether `name` is a valid GAction name (`g_action_name_is_valid`):
/// non-empty, ASCII alphanumerics, `-` and `.` only.
pub(crate) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
}

/// The route for `action`; `app_has` / `win_has` say whether the app or
/// the window has an action of that (unprefixed) name.
pub(crate) fn route(
    action: &str,
    app_has: impl Fn(&str) -> bool,
    win_has: impl Fn(&str) -> bool,
) -> Route {
    if !valid_name(action) {
        return Route::Invalid;
    }
    match action.split_once('.') {
        Some(("app", name)) if app_has(name) => return Route::Direct,
        Some(("win", name)) if win_has(name) => return Route::Direct,
        _ => {}
    }
    Route::Proxy(proxy_name(action))
}

/// `efny.<action>`.
pub(crate) fn proxy_name(action: &str) -> String {
    format!("{PROXY_PREFIX}{action}")
}

/// The action name the exported copy uses for `action` on this route.
pub(crate) fn exported(action: &str, route: &Route) -> Option<String> {
    match route {
        Route::Direct => Some(action.to_string()),
        Route::Proxy(p) => Some(format!("win.{p}")),
        Route::Invalid => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> bool {
        false
    }

    #[test]
    fn app_and_win_actions_that_exist_are_direct() {
        assert_eq!(route("app.about", |n| n == "about", none), Route::Direct);
        assert_eq!(route("win.mode", none, |n| n == "mode"), Route::Direct);
    }

    #[test]
    fn app_and_win_names_that_do_not_exist_are_proxied() {
        assert_eq!(
            route("app.about", none, |n| n == "about"),
            Route::Proxy("efny.app.about".into())
        );
        assert_eq!(
            route("win.close", |n| n == "close", none),
            Route::Proxy("efny.win.close".into())
        );
    }

    #[test]
    fn widget_actions_are_proxied() {
        for a in [
            "page.save",
            "search-options.case-sensitive",
            "view.show-hidden-files",
            "context-menu.copy",
        ] {
            assert_eq!(
                route(a, |_| true, |_| true),
                Route::Proxy(format!("efny.{a}")),
                "{a}"
            );
        }
    }

    #[test]
    fn an_unprefixed_name_is_proxied() {
        assert_eq!(
            route("quit", |_| true, |_| true),
            Route::Proxy("efny.quit".into())
        );
    }

    #[test]
    fn invalid_names_are_not_exported() {
        for a in ["", "page.save!", "a b", "ünï.code", "x::target", "x(1)"] {
            assert_eq!(route(a, |_| true, |_| true), Route::Invalid, "{a:?}");
            assert_eq!(exported(a, &Route::Invalid), None);
        }
    }

    #[test]
    fn exported_names() {
        assert_eq!(
            exported("app.about", &Route::Direct).as_deref(),
            Some("app.about")
        );
        assert_eq!(
            exported("page.save", &Route::Proxy(proxy_name("page.save"))).as_deref(),
            Some("win.efny.page.save")
        );
    }

    #[test]
    fn proxy_names_are_valid_action_names() {
        for a in ["page.save", "a-b.c-d", "x"] {
            assert!(valid_name(&proxy_name(a)), "{a}");
        }
    }
}
