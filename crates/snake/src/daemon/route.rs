//! ActivateItem routing by id prefix, not by the focused source: each
//! prefix names the source that runs the item. Only an id snake offered
//! for the current focus is routed at all (`crate::offered`).

use crate::actions::activate::activate_exported;
use crate::actions::split_detailed;
use crate::atspi::gtk3::ID_PREFIX;
use crate::atspi::{is_widget_scoped, AtspiError};
use crate::dbusmenu::activate_dbusmenu_item;
use crate::gmenu::{activate_gmenu_action, split_target, ActionPaths};
use crate::state::MenuSource;

use super::Daemon;

/// Where an activated item goes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Route {
    /// `g:<action>[::<target>|(<type> <target>)]`: a GMenuModel action, called through
    /// org.gtk.Actions, with its target as the parameter if it has one.
    GMenu(String),
    /// `d:<id>`: a dbusmenu item.
    Dbusmenu(i32),
    /// `x:<action>[::<target>]`: an exported GTK action, called through
    /// org.gtk.Actions on the app's or window's group (S1, M1).
    Exported(String),
    /// `a:<action>`: an AT-SPI frame action (A1).
    Atspi(String),
    /// `n:<path>`: a GTK3 in-tree menu node (G1).
    Gtk3Node(String),
    /// `k:<role>`: a frame menu, which opens rather than activates.
    Frame(String),
    /// No known prefix: route by the focused source, as before K1.
    Legacy,
    /// A known prefix with a malformed rest.
    Invalid,
}

pub(crate) fn parse_route(id: &str, action: &str) -> Route {
    let Some((prefix, rest)) = id.split_once(':') else {
        return Route::Legacy;
    };
    match prefix {
        // An item with a target carries it in the id with its type
        // (`g:win.mode::basic`, `g:win.zoom(int32 2)`, P2-5, RB-6); the
        // action argument is the bare name.
        "g" if rest.contains("::") || rest.ends_with(')') => match split_target(rest) {
            Some((_, Some(_))) => Route::GMenu(rest.into()),
            _ => Route::Invalid,
        },
        // The action argument is what the extension has always sent; the
        // id carries the same name.
        "g" if !action.is_empty() => Route::GMenu(action.into()),
        "g" if !rest.is_empty() => Route::GMenu(rest.into()),
        "d" => rest.parse().ok().filter(|n: &i32| *n >= 0).map_or(Route::Invalid, Route::Dbusmenu),
        // `x:<name>` or `x:<name>::<target>`, a GTK-like detailed name
        // (see `actions::split_detailed`).
        "x" if split_detailed(rest).is_some() => Route::Exported(rest.into()),
        "a" if !rest.is_empty() => Route::Atspi(rest.into()),
        "n" if !rest.is_empty() => Route::Gtk3Node(rest.into()),
        "k" => Route::Frame(rest.into()),
        "g" | "x" | "a" | "n" => Route::Invalid,
        _ => Route::Legacy,
    }
}

impl Daemon {
    /// Runs the item; returns the keystroke the extension should send
    /// instead, when there is one to send (A1-11).
    pub(super) async fn route_activation(&self, item_id: &str, action: &str) -> Option<String> {
        // The context and the offered set are checked for the same focus:
        // an id offered for an earlier focus, or never offered, is refused
        // whatever its prefix, before anything is called.
        let ctx = self.snapshot().await;
        let fallback = {
            let offered = self.state.offered.lock().unwrap();
            if !offered.allows(ctx.generation, item_id, action) {
                eprintln!("  [activate] refused {:?} ({:?}): not offered for the current focus", item_id, action);
                return None;
            }
            offered.fallback(ctx.generation, item_id, action)
        };
        // The bar the click came from shows the installed focus's window;
        // a FocusChanged for another window may be in flight (M1b-7).
        let started = *self.state.focus_started.lock().unwrap();
        if let Some(window_id) = focus_moving_away(started, ctx.generation, ctx.window_id) {
            println!("  [activate] refused {:?}: a focus change to window {} is in flight", item_id, window_id);
            return None;
        }
        let source = ctx.source;
        let conn = &self.state.conn;
        let route = match parse_route(item_id, action) {
            Route::Legacy => match &source {
                // Before K1, GMenuModel leaf ids were the bare action name.
                MenuSource::GMenuModel { .. } if !action.is_empty() => Route::GMenu(action.into()),
                // dbusmenu ids have always been d:-prefixed; anything else
                // was ignored then and is now.
                MenuSource::GMenuModel { .. } | MenuSource::Dbusmenu { .. } => Route::Invalid,
                MenuSource::None => Route::Legacy,
            },
            route => route,
        };
        match (route, &source) {
            (
                Route::GMenu(action),
                MenuSource::GMenuModel { bus_name, menubar_path, app_actions_path, win_actions_path },
            ) => {
                let paths = ActionPaths { app: app_actions_path, win: win_actions_path, menubar: menubar_path };
                activate_gmenu_action(conn, bus_name, paths, &action).await;
            }
            (Route::Dbusmenu(id), MenuSource::Dbusmenu { sender, object_path }) => {
                activate_dbusmenu_item(conn, sender, object_path.as_str(), id).await;
            }
            (Route::GMenu(_) | Route::Dbusmenu(_), _) => {
                eprintln!("  [activate] {} does not belong to the focused app's menu source", item_id);
            }
            (Route::Exported(detailed), _) => {
                // Exported actions run whatever the focused menu source is:
                // the paths are the focused window's, kept on focus.
                let result = match &ctx.actions {
                    Some(paths) => activate_exported(conn, paths, &detailed).await,
                    None => Err("the focused window exports no actions".into()),
                };
                if let Err(e) = result {
                    eprintln!("  [activate] x:{} refused: {}", detailed, e);
                }
            }
            (Route::Atspi(name), _) if ctx.a11y => {
                let result = self.state.a11y.activate(&ctx.window, &name).await.map(|_| ());
                let keys = after_atspi(&name, result, fallback)?;
                // A NotOnFocus comes back only after A1 waited for the
                // window to get the keyboard, so focus may have moved
                // meanwhile; the keystroke would then reach another window
                // (M1b-1). Sent only while the focus is the one it was
                // offered for or a refresh of it (FX-4).
                if !self.still_focused(ctx.generation, ctx.window_id) {
                    println!("  [activate] a:{name}: focus changed during the activation: no keystroke");
                    return None;
                }
                return Some(keys);
            }
            (Route::Gtk3Node(path), _) if ctx.a11y => {
                if let Err(e) = self.state.a11y.click(&ctx.window, &format!("{ID_PREFIX}{path}")).await {
                    eprintln!("  [activate] n:{} refused: {}", path, e);
                }
            }
            (Route::Atspi(_) | Route::Gtk3Node(_), _) => {
                eprintln!("  [activate] {} needs AT-SPI, which is not used for this focus", item_id);
            }
            (Route::Frame(role), _) => eprintln!("  [activate] k:{} is a menu, not an item", role),
            (Route::Invalid, _) => eprintln!("  [activate] malformed item id {:?}", item_id),
            (Route::Legacy, _) => eprintln!("  (no active menu source)"),
        }
        None
    }
}

impl Daemon {
    /// Whether focus `generation` (window `window_id`) still has the
    /// keyboard as far as snake knows: no FocusChanged for another window
    /// started since (`focus_moving_away`), and the offered set is still
    /// that focus's lineage, so no focus of another window was installed
    /// meanwhile. A FocusChanged for the same window (a retry, or the
    /// MenusChanged refresh of S1-15), in flight or installed, holds
    /// nothing back: the keystroke goes to the window that was clicked
    /// (review FX-4). Only the latest FocusChanged started is known, so a
    /// FocusChanged for another window that is followed by one for this
    /// window before either installs does not hold the keystroke back
    /// either; the focus is this window's again by then, and the
    /// extension checks the focused window once more before it sends.
    fn still_focused(&self, generation: u64, window_id: u32) -> bool {
        // Held while the offered set is read, as FocusChanged sets it with
        // focus_seq: nothing starts between the two checks.
        let started = self.state.focus_started.lock().unwrap();
        focus_moving_away(*started, generation, window_id).is_none() && self.state.offered.lock().unwrap().is_current(generation)
    }
}

/// The window of a FocusChanged still in flight when it is another window
/// than the installed focus's (M1b-7), given the latest FocusChanged
/// `started` (generation, window id) and the installed focus's generation
/// and window id.
///
/// Until that FocusChanged installs its context, the installed focus and
/// what was offered for it stay current, and the extension still shows
/// their bar. A click on it then would run in the window the user left:
/// `a:`/`n:` through AT-SPI and `x:win.*`/`g:win.*` in that window's frame
/// or action group, and app-wide items in that app, which may not be the
/// one being focused. Every item is refused until the new focus installs;
/// the extension drops such clicks too (`activate-guard.ts`), so this only
/// backs it up.
///
/// The same window focused again (a retry, or the MenusChanged refresh of
/// S1-15) holds nothing back. Window id 0 (the extension could not read
/// it) is no window and never matches, as in `offered::is_refresh`.
pub(crate) fn focus_moving_away(started: (u64, u32), generation: u64, window_id: u32) -> Option<u32> {
    let (latest, latest_window) = started;
    let same_window = latest_window == window_id && window_id != 0;
    (latest != generation && !same_window).then_some(latest_window)
}

/// After an `a:` activation: the keystroke to send instead, if any. Only
/// a widget-scoped action that was not sent because the window lacks the
/// keyboard or the focus moved (`NotOnFocus`) falls back, and only to the
/// keystroke offered with the item (A1-11, the exception to L1-4). Every
/// other refusal is logged and nothing runs: an absent action is a
/// disabled command, and a timed-out DoAction may have run.
pub(crate) fn after_atspi(name: &str, result: Result<(), AtspiError>, fallback: Option<String>) -> Option<String> {
    match result {
        Ok(()) => None,
        Err(AtspiError::NotOnFocus { .. }) if is_widget_scoped(name) && fallback.is_some() => {
            println!("  [activate] a:{name} not sent to the focused widget: sending its keystroke");
            fallback
        }
        Err(e) => {
            eprintln!("  [activate] a:{} refused: {}", name, e);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{focus_moving_away, parse_route, Route};

    #[test]
    fn a_focus_change_to_another_window_in_flight_refuses_clicks() {
        // No FocusChanged since the installed one (4, window 7).
        assert_eq!(focus_moving_away((4, 7), 4, 7), None);
        // One for window 8 started and is not installed yet.
        assert_eq!(focus_moving_away((5, 8), 4, 7), Some(8));
        assert_eq!(focus_moving_away((9, 8), 4, 7), Some(8));
        // The same window again: a retry or a refresh (S1-15).
        assert_eq!(focus_moving_away((5, 7), 4, 7), None);
        // Window id 0 is no window: never the same one.
        assert_eq!(focus_moving_away((5, 0), 4, 7), Some(0));
        assert_eq!(focus_moving_away((5, 7), 4, 0), Some(7));
        assert_eq!(focus_moving_away((5, 0), 4, 0), Some(0));
        // Nothing in flight: an installed window 0 refuses nothing here.
        assert_eq!(focus_moving_away((4, 0), 4, 0), None);
        // Before the first focus.
        assert_eq!(focus_moving_away((0, 0), 0, 0), None);
    }

    #[test]
    fn each_prefix_routes_to_its_source() {
        assert_eq!(parse_route("g:app.save", "app.save"), Route::GMenu("app.save".into()));
        assert_eq!(parse_route("g:app.save", ""), Route::GMenu("app.save".into()));
        assert_eq!(parse_route("d:42", "42"), Route::Dbusmenu(42));
        assert_eq!(parse_route("x:win.print", "win.print"), Route::Exported("win.print".into()));
        assert_eq!(parse_route("x:win.mode::dark", "win.mode"), Route::Exported("win.mode::dark".into()));
        assert_eq!(parse_route("x:app.zoom::", "app.zoom"), Route::Exported("app.zoom::".into()));
        assert_eq!(parse_route("a:page.save", "page.save"), Route::Atspi("page.save".into()));
        assert_eq!(parse_route("n:/0/2/1", "/0/2/1"), Route::Gtk3Node("/0/2/1".into()));
        assert_eq!(parse_route("k:file", ""), Route::Frame("file".into()));
        assert_eq!(parse_route("k:other:2", ""), Route::Frame("other:2".into()));
    }

    #[test]
    fn a_g_id_with_a_target_routes_with_it() {
        assert_eq!(parse_route("g:win.mode::basic", "win.mode"), Route::GMenu("win.mode::basic".into()));
        assert_eq!(parse_route("g:win.mode::basic", ""), Route::GMenu("win.mode::basic".into()));
        assert_eq!(parse_route("g:win.mode::", "win.mode"), Route::GMenu("win.mode::".into()));
        assert_eq!(parse_route("g:win.mode::a::b", "win.mode"), Route::GMenu("win.mode::a::b".into()));
        assert_eq!(parse_route("g:win.zoom(int32 2)", "win.zoom"), Route::GMenu("win.zoom(int32 2)".into()));
        for id in ["g:win.zoom(int32 x)", "g:win.zoom(string 2)", "g:win.zoom)", "g:(int32 2)"] {
            assert_eq!(parse_route(id, "win.zoom"), Route::Invalid, "{id}");
        }
        // Without a target, the action argument as before.
        assert_eq!(parse_route("g:win.mode", "win.mode"), Route::GMenu("win.mode".into()));
        // A "::" with no valid action name before it.
        for id in ["g:::basic", "g:mode::basic", "g:win.mo de::x", "g:.mode::x"] {
            assert_eq!(parse_route(id, "win.mode"), Route::Invalid, "{id}");
        }
    }

    #[test]
    fn malformed_ids_with_a_known_prefix_are_invalid() {
        for id in ["d:", "d:abc", "d:-1", "g:", "x:", "x:quit", "x:app.", "x:.quit", "x:app.qu it", "x:::dark", "x:app.a..b", "x:app.quit.", "x:app..quit::1", "a:", "n:"] {
            assert_eq!(parse_route(id, ""), Route::Invalid, "{id}");
        }
    }

    #[test]
    fn ids_without_a_known_prefix_route_the_old_way() {
        assert_eq!(parse_route("app.save", "app.save"), Route::Legacy);
        assert_eq!(parse_route("", ""), Route::Legacy);
        assert_eq!(parse_route("z:thing", "thing"), Route::Legacy);
    }
}
