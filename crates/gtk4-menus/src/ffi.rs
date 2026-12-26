//! The libc, GLib, GObject and GIO entry points the module calls, declared
//! by hand (no -sys crates; the set is small and stable). GTK is not here:
//! it is resolved at run time (gtk.rs).
#![allow(non_camel_case_types)]

use std::os::raw::{c_char, c_int, c_uint, c_ulong, c_void};

pub(crate) type gboolean = c_int;
pub(crate) type GType = usize;
pub(crate) type gpointer = *mut c_void;
/// GVariant*, GVariantType*, GMenu*, GMenuModel*, ...: opaque.
pub(crate) type Ptr = *mut c_void;

#[repr(C)]
pub(crate) struct GValue {
    pub(crate) g_type: GType,
    pub(crate) data: [u64; 2],
}

/// GWeakRef: one pointer-sized slot, initialised by g_weak_ref_init.
#[repr(C)]
pub(crate) struct GWeakRef {
    pub(crate) priv_: gpointer,
}

#[repr(C)]
pub(crate) struct DlInfo {
    pub(crate) dli_fname: *const c_char,
    pub(crate) dli_fbase: *mut c_void,
    pub(crate) dli_sname: *const c_char,
    pub(crate) dli_saddr: *mut c_void,
}

/// GList (GTK's window list).
#[repr(C)]
pub(crate) struct GList {
    pub(crate) data: gpointer,
    pub(crate) next: *mut GList,
    pub(crate) prev: *mut GList,
}

pub(crate) const RTLD_NOW: c_int = 2;
pub(crate) const RTLD_NOLOAD: c_int = 4;
pub(crate) const RTLD_NODELETE: c_int = 0x1000;
pub(crate) const G_CONNECT_AFTER: c_uint = 1;
pub(crate) const G_SIGNAL_MATCH_ID: c_uint = 1;
pub(crate) const G_SIGNAL_MATCH_DETAIL: c_uint = 1 << 1;
pub(crate) const G_SIGNAL_MATCH_FUNC: c_uint = 1 << 3;
pub(crate) const G_SIGNAL_MATCH_DATA: c_uint = 1 << 4;
pub(crate) const G_PRIORITY_DEFAULT_IDLE: c_int = 200;
pub(crate) const G_TYPE_BOOLEAN: GType = 5 << 2;

pub(crate) type EmissionHook =
    unsafe extern "C" fn(*mut c_void, c_uint, *const GValue, gpointer) -> gboolean;
pub(crate) type SourceFunc = unsafe extern "C" fn(gpointer) -> gboolean;
pub(crate) type DestroyNotify = unsafe extern "C" fn(gpointer);
/// A GClosureNotify (data, closure).
pub(crate) type ClosureNotify = unsafe extern "C" fn(gpointer, gpointer);

unsafe extern "C" {
    pub(crate) fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    pub(crate) fn dladdr(addr: *const c_void, info: *mut DlInfo) -> c_int;
    pub(crate) fn dlopen(file: *const c_char, mode: c_int) -> *mut c_void;
    pub(crate) safe fn gettid() -> c_int;
    pub(crate) safe fn getpid() -> c_int;

    // GLib
    pub(crate) fn g_free(p: gpointer);
    pub(crate) fn g_idle_add_full(
        prio: c_int,
        f: SourceFunc,
        data: gpointer,
        notify: Option<DestroyNotify>,
    ) -> c_uint;
    pub(crate) fn g_get_application_name() -> *const c_char;
    pub(crate) fn g_get_prgname() -> *const c_char;
    pub(crate) fn g_variant_get_string(v: Ptr, len: *mut usize) -> *const c_char;
    pub(crate) fn g_variant_get_type_string(v: Ptr) -> *const c_char;
    pub(crate) fn g_variant_new_string(s: *const c_char) -> Ptr;
    pub(crate) fn g_variant_new_boolean(b: gboolean) -> Ptr;
    pub(crate) fn g_variant_ref_sink(v: Ptr) -> Ptr;
    pub(crate) fn g_variant_unref(v: Ptr);
    pub(crate) fn g_variant_equal(a: Ptr, b: Ptr) -> gboolean;
    pub(crate) fn g_variant_print(v: Ptr, annotate: gboolean) -> *mut c_char;
    pub(crate) fn g_variant_type_new(s: *const c_char) -> Ptr;
    pub(crate) fn g_variant_type_free(t: Ptr);
    pub(crate) fn g_variant_type_string_is_valid(s: *const c_char) -> gboolean;

    // GObject
    pub(crate) fn g_type_class_ref(t: GType) -> gpointer;
    pub(crate) fn g_type_check_instance_is_a(inst: gpointer, t: GType) -> gboolean;
    pub(crate) fn g_type_name_from_instance(inst: gpointer) -> *const c_char;
    pub(crate) fn g_type_name(t: GType) -> *const c_char;
    pub(crate) fn g_type_parent(t: GType) -> GType;
    pub(crate) fn g_type_from_name(name: *const c_char) -> GType;
    pub(crate) fn g_signal_lookup(name: *const c_char, t: GType) -> c_uint;
    pub(crate) fn g_signal_add_emission_hook(
        id: c_uint,
        detail: u32,
        f: EmissionHook,
        data: gpointer,
        destroy: Option<DestroyNotify>,
    ) -> c_ulong;
    pub(crate) fn g_signal_connect_data(
        inst: gpointer,
        sig: *const c_char,
        f: gpointer,
        data: gpointer,
        destroy: Option<ClosureNotify>,
        flags: c_uint,
    ) -> c_ulong;
    pub(crate) fn g_signal_connect_object(
        inst: gpointer,
        sig: *const c_char,
        f: gpointer,
        gobject: gpointer,
        flags: c_uint,
    ) -> c_ulong;
    pub(crate) fn g_signal_handler_find(
        inst: gpointer,
        mask: c_uint,
        id: c_uint,
        detail: u32,
        closure: gpointer,
        func: gpointer,
        data: gpointer,
    ) -> c_ulong;
    pub(crate) fn g_signal_handlers_disconnect_matched(
        inst: gpointer,
        mask: c_uint,
        id: c_uint,
        detail: u32,
        closure: gpointer,
        func: gpointer,
        data: gpointer,
    ) -> c_uint;
    pub(crate) fn g_signal_parse_name(
        name: *const c_char,
        itype: GType,
        id: *mut c_uint,
        detail: *mut u32,
        force_detail: gboolean,
    ) -> gboolean;
    pub(crate) fn g_value_get_object(v: *const GValue) -> gpointer;
    pub(crate) fn g_object_ref(o: gpointer) -> gpointer;
    pub(crate) fn g_object_unref(o: gpointer);
    pub(crate) fn g_object_get_data(o: gpointer, key: *const c_char) -> gpointer;
    pub(crate) fn g_object_set_data(o: gpointer, key: *const c_char, data: gpointer);
    pub(crate) fn g_object_set_data_full(
        o: gpointer,
        key: *const c_char,
        data: gpointer,
        destroy: Option<DestroyNotify>,
    );
    pub(crate) fn g_object_get(o: gpointer, first: *const c_char, ...);
    pub(crate) fn g_object_class_find_property(class: gpointer, name: *const c_char) -> gpointer;
    pub(crate) fn g_weak_ref_init(r: *mut GWeakRef, o: gpointer);
    pub(crate) fn g_weak_ref_get(r: *mut GWeakRef) -> gpointer;
    pub(crate) fn g_weak_ref_clear(r: *mut GWeakRef);

    // GIO
    pub(crate) fn g_application_get_type() -> GType;
    pub(crate) fn g_application_get_default() -> gpointer;
    pub(crate) fn g_application_get_application_id(app: gpointer) -> *const c_char;
    pub(crate) fn g_application_get_dbus_object_path(app: gpointer) -> *const c_char;
    pub(crate) fn g_desktop_app_info_new(id: *const c_char) -> gpointer;
    pub(crate) fn g_app_info_get_name(info: gpointer) -> *const c_char;
    pub(crate) fn g_menu_new() -> Ptr;
    pub(crate) fn g_menu_remove_all(m: Ptr);
    pub(crate) fn g_menu_append_item(m: Ptr, item: Ptr);
    pub(crate) fn g_menu_item_new(label: *const c_char, action: *const c_char) -> Ptr;
    pub(crate) fn g_menu_item_set_attribute_value(item: Ptr, attr: *const c_char, v: Ptr);
    pub(crate) fn g_menu_item_set_link(item: Ptr, link: *const c_char, model: Ptr);
    pub(crate) fn g_menu_model_get_n_items(m: Ptr) -> c_int;
    pub(crate) fn g_menu_model_iterate_item_attributes(m: Ptr, i: c_int) -> Ptr;
    pub(crate) fn g_menu_attribute_iter_get_next(
        it: Ptr,
        name: *mut *const c_char,
        v: *mut Ptr,
    ) -> gboolean;
    pub(crate) fn g_menu_model_iterate_item_links(m: Ptr, i: c_int) -> Ptr;
    pub(crate) fn g_menu_link_iter_get_next(
        it: Ptr,
        name: *mut *const c_char,
        m: *mut Ptr,
    ) -> gboolean;
    #[cfg(test)]
    pub(crate) fn g_action_name_is_valid(name: *const c_char) -> gboolean;
    pub(crate) fn g_action_get_state(a: gpointer) -> Ptr;
    pub(crate) fn g_action_group_has_action(g: gpointer, name: *const c_char) -> gboolean;
    pub(crate) fn g_action_map_add_action(m: gpointer, a: gpointer);
    pub(crate) fn g_action_map_remove_action(m: gpointer, name: *const c_char);
    pub(crate) fn g_action_map_lookup_action(m: gpointer, name: *const c_char) -> gpointer;
    pub(crate) fn g_simple_action_new(name: *const c_char, ptype: Ptr) -> gpointer;
    pub(crate) fn g_simple_action_new_stateful(
        name: *const c_char,
        ptype: Ptr,
        state: Ptr,
    ) -> gpointer;
    pub(crate) fn g_simple_action_set_enabled(a: gpointer, en: gboolean);
    pub(crate) fn g_simple_action_set_state(a: gpointer, v: Ptr);
}
