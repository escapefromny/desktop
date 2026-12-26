//! The app's menubar: one GMenu per process, set on the GtkApplication
//! (empty) at the first window-added, filled from the active window's own
//! menus (the ones select.rs picks) after it maps, refilled on what
//! triggers.rs watches or when another window becomes active. Only the
//! app's active window fills it (review RA-2): a
//! refill asked for another window marks that window dirty, and it is
//! refilled when it becomes active.

use std::sync::Mutex;

use crate::ffi::*;
use crate::glib::{Obj, cstr, flag, idle_with, set_flag};
use crate::gtk::{app_windows, gtk4};
use crate::guard::guard;
use crate::log::log;
use crate::{buttons, hooks, labels, model, proxy, scan, triggers, window};

/// Object data on a window: a refresh is scheduled.
const KEY_PENDING: &str = "efny-gtk4-menus-pending";
/// Object data on a window: it has been filled from at least once.
const KEY_FILLED: &str = "efny-gtk4-menus-filled";
/// Object data on a window: a refill was asked while it was not active.
const KEY_DIRTY: &str = "efny-gtk4-menus-dirty";

struct State {
    /// Our GMenu (one reference held), 0 before the first window-added.
    menubar: usize,
    stood_down: bool,
    /// What the menubar shows now (Debug form of the built copy), to skip
    /// a refill that would change nothing.
    shown: String,
    /// The primary menu's label, once computed.
    app_label: Option<String>,
}

static STATE: Mutex<State> = Mutex::new(State {
    menubar: 0,
    stood_down: false,
    shown: String::new(),
    app_label: None,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn is_ours(menubar: gpointer) -> bool {
    !menubar.is_null() && state().menubar == menubar as usize
}

pub(crate) fn stood_down() -> bool {
    state().stood_down
}

/// Marks the module as standing down; true the first time. The first time
/// it also empties the module's menubar: a window that realized while it
/// was the app's keeps it as its in-window menubar model (GTK 4.22 does
/// not pick up a menubar set later), so given back show-menubar TRUE it
/// would draw the module's copy of the menus inside the window.
pub(crate) fn stand_down() -> bool {
    let first = !std::mem::replace(&mut state().stood_down, true);
    let mb = state().menubar as gpointer;
    if first && !mb.is_null() {
        unsafe { g_menu_remove_all(mb) };
        state().shown.clear();
    }
    first
}

/// Sets our (empty) menubar on the app if it is not set yet, after hiding
/// the in-window menubar of every window the app already has.
///
/// # Safety
/// `app` is a live GtkApplication.
pub(crate) unsafe fn ensure_menubar(app: gpointer) {
    let g = gtk4();
    if state().menubar != 0 {
        return;
    }
    unsafe {
        for w in app_windows(app) {
            window::hide_menubar(w);
        }
        let mb = g_menu_new();
        state().menubar = mb as usize;
        (g.application_set_menubar)(app, mb);
        log!(
            "menubar set on the app; exported at {}/menus/menubar",
            cstr(g_application_get_dbus_object_path(app))
        );
    }
}

/// Whether `window` takes a refill when it becomes active: it was filled
/// from before, or a refill was deferred while it was in the background.
///
/// # Safety
/// `window` is a live GObject.
pub(crate) unsafe fn wants_refill(window: gpointer) -> bool {
    unsafe { flag(window, KEY_FILLED) || flag(window, KEY_DIRTY) }
}

/// Refreshes from `window` once, from the main loop (coalesced).
///
/// # Safety
/// `window` is a live GtkApplicationWindow.
pub(crate) unsafe fn schedule(window: gpointer, why: &str) {
    unsafe {
        if flag(window, KEY_PENDING) {
            return;
        }
        set_flag(window, KEY_PENDING, true);
        log!("refresh scheduled ({why})");
        idle_with(window, on_idle);
    }
}

unsafe extern "C" fn on_idle(window: gpointer) -> gboolean {
    guard("idle-refresh", 0, || unsafe {
        set_flag(window, KEY_PENDING, false);
        refresh(window);
        0
    })
}

/// Refills the menubar from `window`'s menus.
///
/// # Safety
/// `window` is a live GtkApplicationWindow.
unsafe fn refresh(window: gpointer) {
    let g = gtk4();
    unsafe {
        let app = (g.window_get_application)(window);
        let mb = state().menubar as gpointer;
        if app.is_null() || mb.is_null() || stood_down() {
            return;
        }
        if (g.application_get_menubar)(app) != mb {
            hooks::stand_down(app, "the app replaced the menubar");
            return;
        }
        if (g.application_get_active_window)(app) != window {
            set_flag(window, KEY_DIRTY, true);
            log!("refresh deferred: not the active window");
            return;
        }
        set_flag(window, KEY_DIRTY, false);
        set_flag(window, KEY_FILLED, true);
        let scan = scan::scan(window);
        let mut models = Vec::new();
        let menus: Vec<model::Menu> = scan
            .sources
            .iter()
            .map(|s| model::read(s.model, &mut models))
            .collect();
        triggers::watch(window, &scan, &models);
        let found = scan.sources;
        let keep: Vec<usize> = labels::dedupe(&(0..found.len()).collect::<Vec<_>>(), |a, b| {
            found[*a].model == found[*b].model || menus[*a] == menus[*b]
        })
        .into_iter()
        .filter(|i| menus[*i].copyable())
        .collect();
        let app_label = app_label(app);
        let mains: Vec<(bool, bool)> = keep
            .iter()
            .map(|i| (found[*i].primary, found[*i].main_icon))
            .collect();
        let app_at = labels::app_role(&mains);
        let roles: Vec<bool> = (0..keep.len()).map(|k| Some(k) == app_at).collect();
        let names = keep.iter().zip(&roles).map(|(i, app_role)| {
            if *app_role {
                Some(app_label.clone())
            } else {
                found[*i].label.clone()
            }
        });
        let names = labels::finish(names.collect());
        let popovers: Vec<(gpointer, gpointer, &model::Menu)> = found
            .iter()
            .zip(&menus)
            .filter(|(s, _)| !s.popover.is_null())
            .map(|(s, m)| (s.owner, s.popover, m))
            .collect();
        let buttons = buttons::read(window, &popovers);
        let mut refill = proxy::Refill::new(window, app, &buttons);
        let mut items = 0;
        let copies: Vec<Obj> = keep
            .iter()
            .map(|i| {
                items += menus[*i].action_count();
                let owner = found[*i].owner;
                model::build(&menus[*i], &mut |action, target| {
                    refill.rewrite(action, target, owner)
                })
            })
            .collect();
        let shown = format!(
            "{names:?} {:?}",
            copies
                .iter()
                .map(|c| model::read(c.ptr(), &mut Vec::new()))
                .collect::<Vec<_>>()
        );
        if state().shown == shown {
            log!("refresh: unchanged ({} menus)", names.len());
            return;
        }
        g_menu_remove_all(mb);
        for ((copy, name), app_role) in copies.iter().zip(&names).zip(&roles) {
            let mut attrs = vec![("x-efny-source", crate::SOURCE_MARK.to_string())];
            match (app_role, name) {
                (true, _) => attrs.push(("x-efny-role", "app".to_string())),
                (false, None) => attrs.push(("x-efny-role", "untitled".to_string())),
                (false, Some(_)) => {}
            }
            g_menu_append_item(mb, model::top_item(name.as_deref(), copy, &attrs).ptr());
        }
        state().shown = shown;
        log!(
            "refresh: {} menus {names:?} from {} sources, {items} items",
            names.len(),
            found.len()
        );
    }
}

/// The primary menu's label (computed once: the .desktop lookup reads the
/// desktop file index).
unsafe fn app_label(app: gpointer) -> String {
    if let Some(l) = state().app_label.clone() {
        return l;
    }
    let l = labels::app_label(&unsafe { scan::app_names(app) });
    state().app_label = Some(l.clone());
    l
}
