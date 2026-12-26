//! GTK 4 entry points, resolved at run time with dlsym(RTLD_DEFAULT): the
//! module never links GTK, and resolves nothing in a process that has no
//! GTK 4 loaded (GTK 3 apps, `gio`, `gsettings`).

use std::os::raw::{c_char, c_uint, c_void};
use std::sync::OnceLock;

use crate::ffi::{GList, GType, dlsym, gboolean, gpointer};
use crate::log::log;

macro_rules! gtk_table {
    ($($field:ident: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        /// The GTK 4 functions the module calls (`gtk_<field>`).
        pub(crate) struct Gtk {
            $(pub(crate) $field: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
        }

        /// # Safety
        /// The process's `gtk_*` symbols, if any, are GTK 4's.
        unsafe fn resolve_all() -> Option<Gtk> {
            Some(Gtk { $($field: unsafe { sym(concat!("gtk_", stringify!($field), "\0"))? },)* })
        }
    };
}

gtk_table! {
    application_get_type: fn() -> GType;
    application_window_get_type: fn() -> GType;
    menu_button_get_type: fn() -> GType;
    popover_menu_get_type: fn() -> GType;
    actionable_get_type: fn() -> GType;
    application_set_menubar: fn(gpointer, gpointer);
    application_get_menubar: fn(gpointer) -> gpointer;
    application_get_active_window: fn(gpointer) -> gpointer;
    application_get_windows: fn(gpointer) -> *mut GList;
    application_window_set_show_menubar: fn(gpointer, gboolean);
    application_window_get_show_menubar: fn(gpointer) -> gboolean;
    menu_button_get_menu_model: fn(gpointer) -> gpointer;
    menu_button_get_primary: fn(gpointer) -> gboolean;
    menu_button_get_label: fn(gpointer) -> *const c_char;
    menu_button_get_icon_name: fn(gpointer) -> *const c_char;
    menu_button_get_popover: fn(gpointer) -> gpointer;
    popover_menu_get_menu_model: fn(gpointer) -> gpointer;
    widget_get_first_child: fn(gpointer) -> gpointer;
    widget_get_next_sibling: fn(gpointer) -> gpointer;
    widget_get_parent: fn(gpointer) -> gpointer;
    widget_get_realized: fn(gpointer) -> gboolean;
    widget_get_sensitive: fn(gpointer) -> gboolean;
    widget_get_visible: fn(gpointer) -> gboolean;
    widget_get_tooltip_text: fn(gpointer) -> *const c_char;
    widget_has_css_class: fn(gpointer, *const c_char) -> gboolean;
    window_get_application: fn(gpointer) -> gpointer;
    widget_class_query_action: fn(gpointer, c_uint, *mut GType, *mut *const c_char, *mut *const c_void, *mut *const c_char) -> gboolean;
    widget_activate_action_variant: fn(gpointer, *const c_char, *mut c_void) -> gboolean;
    actionable_get_action_name: fn(gpointer) -> *const c_char;
}

/// `name` (NUL-terminated) as a function pointer of type `T`.
unsafe fn sym<T: Copy>(name: &str) -> Option<T> {
    debug_assert!(name.ends_with('\0'));
    let p = unsafe { dlsym(std::ptr::null_mut(), name.as_ptr().cast()) };
    if p.is_null() {
        return None;
    }
    assert_eq!(size_of::<T>(), size_of::<*mut c_void>());
    Some(unsafe { std::mem::transmute_copy(&p) })
}

static GTK: OnceLock<Gtk> = OnceLock::new();

/// GTK 4, when the process has it loaded; None otherwise (GTK 3 shares
/// some of these names: the major version tells them apart). Only a
/// success is cached: a GJS or PyGObject app loads GTK 4 through GI after
/// GIO loaded this module.
pub(crate) fn gtk() -> Option<&'static Gtk> {
    if let Some(g) = GTK.get() {
        return Some(g);
    }
    let major: unsafe extern "C" fn() -> c_uint = unsafe { sym("gtk_get_major_version\0") }?;
    let major = unsafe { major() };
    if major != 4 {
        log!("GTK major version {major}: not GTK 4");
        return None;
    }
    let Some(g) = (unsafe { resolve_all() }) else {
        log!("GTK 4 is missing a symbol the module needs");
        return None;
    };
    Some(GTK.get_or_init(|| g))
}

/// `gtk()` for code that only runs after GTK 4 was found (a hook installed
/// because of it).
pub(crate) fn gtk4() -> &'static Gtk {
    GTK.get().expect("GTK 4 resolved before any hook")
}

/// Pre-order walk over `w` and every descendant (popovers included: they
/// are children of the widget they are attached to).
///
/// # Safety
/// `w` is a live GtkWidget.
pub(crate) unsafe fn walk(w: gpointer, f: &mut dyn FnMut(gpointer)) {
    unsafe {
        walk_pruned(w, &mut |w| {
            f(w);
            true
        })
    };
}

/// `walk`, but the descendants of a widget for which `f` returns false are
/// skipped.
///
/// # Safety
/// `w` is a live GtkWidget.
pub(crate) unsafe fn walk_pruned(w: gpointer, f: &mut dyn FnMut(gpointer) -> bool) {
    let g = gtk4();
    if !f(w) {
        return;
    }
    let mut c = unsafe { (g.widget_get_first_child)(w) };
    while !c.is_null() {
        unsafe { walk_pruned(c, f) };
        c = unsafe { (g.widget_get_next_sibling)(c) };
    }
}

/// The app's GtkApplicationWindows, in GTK's order.
///
/// # Safety
/// `app` is a live GtkApplication.
pub(crate) unsafe fn app_windows(app: gpointer) -> Vec<gpointer> {
    let g = gtk4();
    let mut out = Vec::new();
    unsafe {
        let mut l = (g.application_get_windows)(app);
        while !l.is_null() {
            let w = (*l).data;
            if crate::ffi::g_type_check_instance_is_a(w, (g.application_window_get_type)()) != 0 {
                out.push(w);
            }
            l = (*l).next;
        }
    }
    out
}
