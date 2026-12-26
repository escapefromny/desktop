//! Window proxies (`win.efny.<action>`) for menu actions D-Bus cannot reach
//! (actions.rs decides which). A proxy activates the original from the
//! widget that owns the menu, so GTK resolves it exactly as the app's own
//! menu would.
//!
//! The owner is the one of the latest refill (review RA-1): every refill
//! re-targets each proxy in place to the first source (in scan order) that
//! shows its action, and moves its mirroring to that source's widgets.
//! Between the app replacing a widget and the next refill, a proxy still
//! names the old one (alive: the old widget acts; gone: nothing happens,
//! logged). Refills follow model changes, popover maps, menu-model changes
//! and active-window changes, not every widget-tree change.
//!
//! State (P2-4, decided): the module never builds a popover. A proxy is
//! enabled and stateless until the app's own popover has been built once;
//! from then on it mirrors the GtkModelButton GTK made for the item
//! (buttons.rs: `sensitive`/`visible` for enabled, `active` for a check
//! item), the only public view of a widget action's state. A proxy of a
//! property action (gtk_widget_class_install_property_action) is stateful
//! from the start (propstate.rs). Proxies with a parameter (radio items)
//! stay stateless.

use std::collections::HashSet;
use std::ffi::CString;

use crate::actions::{self, Route};
use crate::buttons::{Buttons, enabled, get_bool, has_prop};
use crate::ffi::*;
use crate::glib::{Variant, Weak, connect_object_once, cs};
use crate::gtk::gtk4;
use crate::guard::guard;
use crate::log::log;
use crate::propstate;

/// Object data on a proxy: its `Target` (freed with the proxy).
const KEY_TARGET: &str = "efny-gtk4-menus-target";

/// One refill's view of the window's proxies.
pub(crate) struct Refill<'a> {
    window: gpointer,
    app: gpointer,
    buttons: &'a Buttons,
    /// Proxies already targeted by an earlier source of this refill.
    claimed: HashSet<String>,
}

impl<'a> Refill<'a> {
    pub(crate) fn new(window: gpointer, app: gpointer, buttons: &'a Buttons) -> Self {
        Refill {
            window,
            app,
            buttons,
            claimed: HashSet::new(),
        }
    }

    /// The action name the exported copy uses for `action`, creating or
    /// re-targeting its proxy when it needs one.
    ///
    /// # Safety
    /// `owner` is a live widget of the window, the window a live
    /// GtkApplicationWindow of the GtkApplication `app`.
    pub(crate) unsafe fn rewrite(
        &mut self,
        action: &str,
        target_type: Option<&str>,
        owner: gpointer,
    ) -> Option<String> {
        let has = |group: gpointer| {
            move |name: &str| unsafe { g_action_group_has_action(group, cs(name).as_ptr()) != 0 }
        };
        let route = actions::route(action, has(self.app), has(self.window));
        if let Route::Proxy(name) = &route
            && self.claimed.insert(name.clone())
        {
            unsafe { self.ensure(name, action, target_type, owner) };
        }
        actions::exported(action, &route)
    }

    unsafe fn ensure(&self, pname: &str, action: &str, target_type: Option<&str>, owner: gpointer) {
        let window = self.window;
        let button = self.buttons.get(owner, action);
        unsafe {
            let prop = if target_type.is_none() {
                propstate::find(owner, action)
            } else {
                None
            };
            let state = match &prop {
                Some((w, p)) => Some(get_bool(*w, p)),
                None if target_type.is_none() => button.and_then(|b| b.toggle),
                None => None,
            };
            let mut proxy = g_action_map_lookup_action(window, cs(pname).as_ptr());
            let stateful = |p| Variant::take(g_action_get_state(p)).is_some();
            if !proxy.is_null() && state.is_some() && !stateful(proxy) {
                // The app's popover now exists: replace the stateless proxy.
                g_action_map_remove_action(window, cs(pname).as_ptr());
                log!("  {pname}: now stateful");
                proxy = std::ptr::null_mut();
            }
            if proxy.is_null() {
                proxy = create(pname, action, target_type, owner, state);
                if proxy.is_null() {
                    return;
                }
                g_action_map_add_action(window, proxy);
                g_object_unref(proxy);
                log!("  proxy win.{pname} -> {action} (param {target_type:?}, state {state:?})");
            }
            let Some(target) = target_of(proxy) else {
                return;
            };
            if target.owner.get().map(|o| o.ptr()) != Some(owner) {
                target.owner = Weak::new(owner);
                log!("  {pname}: re-targeted");
            }
            // What it mirrors: the new source's widgets only.
            let mut watch = Vec::new();
            if let Some((w, p)) = &prop {
                let sig = format!("notify::{p}");
                connect_object_once(*w, &sig, on_prop_notify as gpointer, proxy, 0);
                watch.push(*w);
            }
            match button {
                Some(b) => {
                    g_simple_action_set_enabled(proxy, b.enabled.into());
                    for sig in ["notify::sensitive", "notify::visible", "notify::active"] {
                        if sig != "notify::active" || has_prop(b.widget, "active") {
                            connect_object_once(
                                b.widget,
                                sig,
                                on_button_notify as gpointer,
                                proxy,
                                0,
                            );
                        }
                    }
                    watch.push(b.widget);
                }
                None => g_simple_action_set_enabled(proxy, 1),
            }
            for old in &mut target.watched {
                if let Some(o) = old.get()
                    && !watch.contains(&o.ptr())
                {
                    // Only the module's handlers carry the proxy as data.
                    let mask = G_SIGNAL_MATCH_DATA;
                    let null = std::ptr::null_mut();
                    g_signal_handlers_disconnect_matched(o.ptr(), mask, 0, 0, null, null, proxy);
                }
            }
            target.watched = watch.iter().map(|w| Weak::new(*w)).collect();
            if let Some(on) = state
                && stateful(proxy)
            {
                g_simple_action_set_state(proxy, Variant::boolean(on).ptr());
            }
        }
    }
}

/// What a proxy activates (the original action, from its owner widget)
/// and the widgets whose notify handlers feed it.
struct Target {
    owner: Weak,
    action: CString,
    watched: Vec<Weak>,
}

/// The `Target` of a proxy the module made.
///
/// # Safety
/// `proxy` is a live GObject; the main thread (the only one touching it).
unsafe fn target_of<'a>(proxy: gpointer) -> Option<&'a mut Target> {
    unsafe { (g_object_get_data(proxy, cs(KEY_TARGET).as_ptr()) as *mut Target).as_mut() }
}

/// A new GSimpleAction `pname` (one reference returned), or NULL.
unsafe fn create(
    pname: &str,
    action: &str,
    target_type: Option<&str>,
    owner: gpointer,
    state: Option<bool>,
) -> gpointer {
    unsafe {
        let ptype = match target_type {
            Some(t) if g_variant_type_string_is_valid(cs(t).as_ptr()) != 0 => {
                g_variant_type_new(cs(t).as_ptr())
            }
            Some(t) => {
                log!("  {action}: invalid target type {t:?}: no proxy");
                return std::ptr::null_mut();
            }
            None => std::ptr::null_mut(),
        };
        let proxy = match state {
            Some(on) if ptype.is_null() => {
                g_simple_action_new_stateful(cs(pname).as_ptr(), ptype, Variant::boolean(on).ptr())
            }
            _ => g_simple_action_new(cs(pname).as_ptr(), ptype),
        };
        if !ptype.is_null() {
            g_variant_type_free(ptype);
        }
        let target = Box::into_raw(Box::new(Target {
            owner: Weak::new(owner),
            action: cs(action),
            watched: Vec::new(),
        }));
        let free: DestroyNotify = free_target;
        g_object_set_data_full(proxy, cs(KEY_TARGET).as_ptr(), target.cast(), Some(free));
        let null = std::ptr::null_mut();
        g_signal_connect_data(
            proxy,
            cs("activate").as_ptr(),
            on_activate as gpointer,
            null,
            None,
            0,
        );
        // SetState from D-Bus: activate the original (it toggles) when the
        // requested state differs; the state follows from the app.
        let f = on_change_state as gpointer;
        g_signal_connect_data(proxy, cs("change-state").as_ptr(), f, null, None, 0);
        proxy
    }
}

unsafe extern "C" fn free_target(data: gpointer) {
    guard("free-target", (), || {
        drop(unsafe { Box::from_raw(data as *mut Target) })
    })
}

unsafe fn activate_original(proxy: gpointer, param: Ptr) {
    let Some(target) = (unsafe { target_of(proxy) }) else {
        return;
    };
    let Some(owner) = target.owner.get() else {
        log!(
            "proxy activate {}: owner widget gone",
            target.action.to_string_lossy()
        );
        return;
    };
    let ok = unsafe {
        (gtk4().widget_activate_action_variant)(owner.ptr(), target.action.as_ptr(), param)
    } != 0;
    log!(
        "proxy activate {} -> {}",
        target.action.to_string_lossy(),
        if ok { "activated" } else { "NOT FOUND" }
    );
}

unsafe extern "C" fn on_activate(action: gpointer, param: Ptr, _data: gpointer) {
    guard("proxy-activate", (), || unsafe {
        activate_original(action, param)
    })
}

unsafe extern "C" fn on_change_state(action: gpointer, value: Ptr, _data: gpointer) {
    guard("proxy-change-state", (), || unsafe {
        let cur = Variant::take(g_action_get_state(action));
        let differs = cur.is_none_or(|c| g_variant_equal(c.ptr(), value) == 0);
        if differs {
            activate_original(action, std::ptr::null_mut());
        }
    })
}

/// A mirrored GtkModelButton changed: copy enabled (and toggle) state.
unsafe extern "C" fn on_button_notify(button: gpointer, _pspec: gpointer, proxy: gpointer) {
    guard("mirror-notify", (), || unsafe {
        g_simple_action_set_enabled(proxy, enabled(button).into());
        // Only a stateful (boolean) proxy takes a state.
        if Variant::take(g_action_get_state(proxy)).is_some() && has_prop(button, "active") {
            g_simple_action_set_state(proxy, Variant::boolean(get_bool(button, "active")).ptr());
        }
    })
}

/// The property behind a property action changed.
unsafe extern "C" fn on_prop_notify(widget: gpointer, pspec: gpointer, proxy: gpointer) {
    guard("property-notify", (), || unsafe {
        let prop = propstate::pspec_name(pspec);
        g_simple_action_set_state(proxy, Variant::boolean(get_bool(widget, &prop)).ptr());
    })
}
