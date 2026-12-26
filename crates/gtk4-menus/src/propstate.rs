//! Toggle state for proxies of GTK property actions
//! (gtk_widget_class_install_property_action): the action's state is a
//! boolean property of the widget that installed it, readable and notified
//! at any time, before the app's popover was ever built too.

use std::os::raw::c_char;

use crate::ffi::*;
use crate::glib::{cstr, type_name};
use crate::gtk::gtk4;
use crate::log::log;

/// The head of a GParamSpec (gobject/gparam.h), for its name and value
/// type.
#[repr(C)]
struct ParamSpecHead {
    g_type_instance: gpointer,
    name: *const c_char,
    flags: u32,
    value_type: GType,
}

/// The name of a GParamSpec.
///
/// # Safety
/// `pspec` is a live GParamSpec.
pub(crate) unsafe fn pspec_name(pspec: gpointer) -> String {
    unsafe { cstr((*(pspec as *const ParamSpecHead)).name) }
}

/// The widget at or above `owner` whose class installed `action`, and the
/// boolean property behind it, if it is a property action.
///
/// # Safety
/// `owner` is a live GtkWidget.
pub(crate) unsafe fn find(owner: gpointer, action: &str) -> Option<(gpointer, String)> {
    let g = gtk4();
    let mut w = owner;
    unsafe {
        while !w.is_null() {
            let class = *(w as *const gpointer);
            let mut i = 0;
            loop {
                let (mut ty, mut name, mut ptype, mut prop) =
                    (0, std::ptr::null(), std::ptr::null(), std::ptr::null());
                if (g.widget_class_query_action)(
                    class, i, &mut ty, &mut name, &mut ptype, &mut prop,
                ) == 0
                {
                    break;
                }
                if cstr(name) == action {
                    if prop.is_null() {
                        return None;
                    }
                    let pspec = g_object_class_find_property(class, prop) as *const ParamSpecHead;
                    if pspec.is_null() || (*pspec).value_type != G_TYPE_BOOLEAN {
                        return None;
                    }
                    log!(
                        "  {action}: property action, state from {}:{}",
                        type_name(w),
                        cstr(prop)
                    );
                    return Some((w, cstr(prop)));
                }
                i += 1;
            }
            w = (g.widget_get_parent)(w);
        }
    }
    None
}
