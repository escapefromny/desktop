//! Where the module hooks into the app: an emission hook on GtkApplication
//! `window-added` (the export point: before the window realizes), a
//! one-time look at GApplication `startup` for apps that load GTK 4 after
//! the module (GJS, PyGObject), the windows that already exist at load, and
//! the per-window and per-app handlers.

use std::os::raw::c_uint;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::ffi::*;
use crate::glib::{connect_once, cs, type_name};
use crate::gtk::{app_windows, gtk, gtk4};
use crate::guard::guard;
use crate::log::log;
use crate::{export, window};

static INSTALLED: AtomicBool = AtomicBool::new(false);

/// GTK 4 is loaded: hooks `window-added` and takes the windows that
/// already exist. Once per process.
pub(crate) fn install() {
    if INSTALLED.swap(true, Ordering::SeqCst) {
        return;
    }
    let g = gtk4();
    unsafe {
        let gtk_app = (g.application_get_type)();
        g_type_class_ref(gtk_app);
        let id = g_signal_lookup(cs("window-added").as_ptr(), gtk_app);
        if id == 0 {
            log!("GtkApplication has no window-added signal: inert");
            return;
        }
        g_signal_add_emission_hook(id, 0, on_window_added, std::ptr::null_mut(), None);
        log!("hooked GtkApplication window-added");
        // GIO may load modules from a worker thread (an extension-point
        // lookup off the main thread); GTK is only touched on the main one.
        if gettid() == getpid() {
            take_existing();
        } else {
            log!("loaded off the main thread: existing windows from the main loop");
            g_idle_add_full(
                G_PRIORITY_DEFAULT_IDLE,
                on_idle_existing,
                std::ptr::null_mut(),
                None,
            );
        }
    }
}

unsafe extern "C" fn on_idle_existing(_data: gpointer) -> gboolean {
    guard("existing-windows", 0, || {
        unsafe { take_existing() };
        0
    })
}

/// The windows the default GtkApplication already has.
///
/// # Safety
/// On the main thread, GTK 4 resolved.
unsafe fn take_existing() {
    let g = gtk4();
    unsafe {
        let app = g_application_get_default();
        if app.is_null() || g_type_check_instance_is_a(app, (g.application_get_type)()) == 0 {
            return;
        }
        for w in app_windows(app) {
            window_added(app, w, "existing at load");
        }
    }
}

/// No GTK 4 at load: looks once more at the first GApplication `startup`
/// (a GIO-only hook). A GJS or PyGObject app has loaded GTK 4 by then; a
/// GTK 3 or GIO-only GApplication has not, and the module stays inert.
pub(crate) fn install_late() {
    unsafe {
        let ty = g_application_get_type();
        g_type_class_ref(ty);
        let id = g_signal_lookup(cs("startup").as_ptr(), ty);
        if id != 0 {
            g_signal_add_emission_hook(id, 0, on_late_startup, std::ptr::null_mut(), None);
        }
    }
    log!("no GTK 4 yet: looking again at GApplication startup");
}

unsafe extern "C" fn on_late_startup(
    _hint: gpointer,
    _n: c_uint,
    _params: *const GValue,
    _data: gpointer,
) -> gboolean {
    guard("late-startup", 0, || {
        match gtk() {
            Some(_) => {
                log!("GTK 4 present at startup (loaded after the module)");
                install();
            }
            None => log!("startup: still no GTK 4: inert"),
        }
        0 // one look: the hook removes itself
    })
}

unsafe extern "C" fn on_window_added(
    _hint: gpointer,
    n: c_uint,
    params: *const GValue,
    _data: gpointer,
) -> gboolean {
    // TRUE keeps the hook, also after a caught panic.
    guard("window-added", 1, || {
        if n >= 2 {
            unsafe {
                window_added(
                    g_value_get_object(params),
                    g_value_get_object(params.add(1)),
                    "window-added",
                )
            };
        }
        1
    })
}

/// A window joined the app (or existed at load). Runs before GTK's own
/// handler, so before the window can realize.
///
/// # Safety
/// `app` is a live GtkApplication, `window` a live GtkWindow.
unsafe fn window_added(app: gpointer, window: gpointer, why: &str) {
    let g = gtk4();
    unsafe {
        log!("{why}: {} {window:?}", type_name(window));
        if g_type_check_instance_is_a(window, (g.application_window_get_type)()) == 0 {
            log!("  not a GtkApplicationWindow: left alone");
            return;
        }
        if export::stood_down() {
            return;
        }
        let own = (g.application_get_menubar)(app);
        if !own.is_null() && !export::is_ours(own) {
            stand_down(app, "the app has its own menubar");
            return;
        }
        window::hide_menubar(window);
        export::ensure_menubar(app);
        connect_once(
            app,
            "notify::active-window",
            on_active_window as gpointer,
            0,
        );
        connect_once(app, "notify::menubar", on_menubar as gpointer, 0);
        if (g.widget_get_realized)(window) != 0 {
            // GTK announced this window's D-Bus properties at realize:
            // a menubar set now never reaches Mutter for it.
            log!("  already realized: cannot export for this window");
            return;
        }
        connect_once(window, "map", on_map as gpointer, G_CONNECT_AFTER);
    }
}

/// The app set a menubar of its own: leave it alone, and give back the
/// windows the in-window menubar setting they had.
///
/// # Safety
/// `app` is a live GtkApplication.
pub(crate) unsafe fn stand_down(app: gpointer, why: &str) {
    if export::stand_down() {
        log!("standing down: {why}");
        for w in unsafe { app_windows(app) } {
            unsafe { window::restore_menubar(w) };
        }
    }
}

unsafe extern "C" fn on_map(window: gpointer, _data: gpointer) {
    guard("map", (), || unsafe { export::schedule(window, "map") })
}

unsafe extern "C" fn on_active_window(app: gpointer, _pspec: gpointer, _data: gpointer) {
    guard("active-window", (), || unsafe {
        let g = gtk4();
        let w = (g.application_get_active_window)(app);
        if !w.is_null()
            && g_type_check_instance_is_a(w, (g.application_window_get_type)()) != 0
            && export::wants_refill(w)
        {
            export::schedule(w, "active-window");
        }
    })
}

unsafe extern "C" fn on_menubar(app: gpointer, _pspec: gpointer, _data: gpointer) {
    guard("menubar-notify", (), || unsafe {
        let mb = (gtk4().application_get_menubar)(app);
        if !export::is_ours(mb) {
            stand_down(app, "the app replaced the menubar");
        }
    })
}
