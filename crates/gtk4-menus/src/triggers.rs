//! What refills the menubar from a window (export::schedule): a change of a
//! source model at any depth, the map of a source's popover (P2-4: proxies
//! may become stateful), a menu button the rule takes getting a model or
//! a popover, or its GtkPopoverMenu popover getting a model (G1), and
//! a stack of the window outside any popup showing another page (RA2-3: a
//! hidden page's menus are not exported). Only these are watched, so
//! nothing a left-out popover or button does triggers a refill.

use crate::export::schedule;
use crate::ffi::*;
use crate::glib::connect_object_once;
use crate::guard::guard;
use crate::scan::Scan;

/// items-changed of a source model (any depth); `window` is the data of
/// `g_signal_connect_object`.
unsafe extern "C" fn on_source_changed(
    _model: gpointer,
    _pos: i32,
    _removed: i32,
    _added: i32,
    window: gpointer,
) {
    guard("items-changed", (), || unsafe {
        schedule(window, "items-changed")
    })
}

/// A menu button of the window, or its GtkPopoverMenu popover, got a
/// (new) model.
unsafe extern "C" fn on_model_set(_obj: gpointer, _pspec: gpointer, window: gpointer) {
    guard("menu-model-notify", (), || unsafe {
        schedule(window, "menu-model")
    })
}

/// A menu button of the window got a (new) popover: its model may now come
/// from it, or no longer (G1). GTK 4.22 notifies menu-model with it; this
/// does not count on that.
unsafe extern "C" fn on_popover_set(_button: gpointer, _pspec: gpointer, window: gpointer) {
    guard("menu-model-notify", (), || unsafe {
        schedule(window, "popover")
    })
}

/// map of one of the window's popovers: the app built (or showed) it.
unsafe extern "C" fn on_popover_map(_popover: gpointer, window: gpointer) {
    guard("popover-map", (), || unsafe {
        schedule(window, "popover map")
    })
}

/// A stack of the window shows another page.
unsafe extern "C" fn on_visible_child(_stack: gpointer, _pspec: gpointer, window: gpointer) {
    guard("visible-child-notify", (), || unsafe {
        schedule(window, "visible-child")
    })
}

/// Watches what `scan` (of `window`) found, and `models` (every source
/// model, at any depth), for refills; each handler once per object, gone
/// with `window`.
///
/// # Safety
/// `window` and every object in `scan` and `models` are live.
pub(crate) unsafe fn watch(window: gpointer, scan: &Scan, models: &[Ptr]) {
    let on = |obj: gpointer, sig: &str, f: gpointer| unsafe {
        connect_object_once(obj, sig, f, window, G_CONNECT_AFTER)
    };
    for b in &scan.menu_buttons {
        on(*b, "notify::menu-model", on_model_set as gpointer);
        on(*b, "notify::popover", on_popover_set as gpointer);
    }
    for p in &scan.popover_menus {
        on(*p, "notify::menu-model", on_model_set as gpointer);
    }
    for s in &scan.stacks {
        on(*s, "notify::visible-child", on_visible_child as gpointer);
    }
    for m in models {
        on(*m, "items-changed", on_source_changed as gpointer);
    }
    for s in &scan.sources {
        if !s.popover.is_null() {
            on(s.popover, "map", on_popover_map as gpointer);
        }
    }
}
