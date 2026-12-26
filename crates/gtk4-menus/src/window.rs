//! A window's in-window menubar setting: hidden while the module exports
//! the app menubar (the shell shows it instead), given back when the
//! module stands down.
//!
//! The setting is watched while the module is active (review RA-4): when
//! the app itself changes it, that becomes what the window gets back, and
//! TRUE is hidden again (else GTK would draw the exported menus inside the
//! window).

use crate::export;
use crate::ffi::*;
use crate::glib::{connect_once, cs};
use crate::gtk::gtk4;
use crate::guard::guard;
use crate::log::log;

/// Object data on a window: its show-menubar before the module changed it,
/// or as the app set it since (1 = FALSE, 2 = TRUE).
const KEY_PRIOR: &str = "efny-gtk4-menus-prior-show-menubar";
/// Object data on a window: the value (1 = FALSE, 2 = TRUE) of a
/// show-menubar change the module made whose notify has not been seen yet
/// (GObject may deliver it after the setter returned).
const KEY_PENDING: &str = "efny-gtk4-menus-pending-show-menubar";

unsafe fn set_prior(window: gpointer, show: bool) {
    let prior = 1 + usize::from(show);
    unsafe {
        g_object_set_data(
            window,
            cs(KEY_PRIOR).as_ptr(),
            std::ptr::without_provenance_mut(prior),
        )
    };
}

unsafe fn get_show(window: gpointer) -> bool {
    unsafe { (gtk4().application_window_get_show_menubar)(window) != 0 }
}

/// Sets show-menubar, marked as the module's own change (only a real
/// change notifies, so only that is marked).
unsafe fn set_show(window: gpointer, show: bool) {
    unsafe {
        if get_show(window) == show {
            return;
        }
        let mark = std::ptr::without_provenance_mut(1 + usize::from(show));
        g_object_set_data(window, cs(KEY_PENDING).as_ptr(), mark);
        (gtk4().application_window_set_show_menubar)(window, show.into());
    }
}

/// Hides the in-window menubar GTK would add for the app menubar (the
/// shell shows it instead), remembering what the window had, and watches
/// the setting from then on.
///
/// # Safety
/// `window` is a live GtkApplicationWindow.
pub(crate) unsafe fn hide_menubar(window: gpointer) {
    unsafe {
        if g_object_get_data(window, cs(KEY_PRIOR).as_ptr()).is_null() {
            set_prior(window, get_show(window));
            connect_once(
                window,
                "notify::show-menubar",
                on_show_menubar as gpointer,
                0,
            );
            set_show(window, false);
        }
    }
}

/// Gives `window` back the show-menubar it had before `hide_menubar`, or
/// that the app set since.
///
/// # Safety
/// `window` is a live GtkApplicationWindow.
pub(crate) unsafe fn restore_menubar(window: gpointer) {
    unsafe {
        let key = cs(KEY_PRIOR);
        let prior = g_object_get_data(window, key.as_ptr()) as usize;
        if prior != 0 {
            g_object_set_data(window, key.as_ptr(), std::ptr::null_mut());
            set_show(window, prior == 2);
        }
    }
}

/// The window's show-menubar changed: by the module (its pending mark),
/// or by the app.
unsafe extern "C" fn on_show_menubar(window: gpointer, _pspec: gpointer, _data: gpointer) {
    guard("show-menubar-notify", (), || unsafe {
        let show = get_show(window);
        let key = cs(KEY_PENDING);
        let pending = g_object_get_data(window, key.as_ptr()) as usize;
        if pending != 0 {
            g_object_set_data(window, key.as_ptr(), std::ptr::null_mut());
            if pending == 1 + usize::from(show) {
                return;
            }
        }
        let watched = !g_object_get_data(window, cs(KEY_PRIOR).as_ptr()).is_null();
        if !watched || export::stood_down() {
            return;
        }
        set_prior(window, show);
        log!("show-menubar {show} set by the app (given back on stand-down)");
        if show {
            set_show(window, false);
            log!("  hidden again: the shell shows the menubar");
        }
    })
}
