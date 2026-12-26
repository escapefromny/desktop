//! Small owning wrappers and helpers over the GLib/GObject FFI, so the rest
//! of the module does not count references by hand.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_uint};

use crate::ffi::*;

/// A copy of a NUL-terminated string GLib/GTK returned (NULL gives "").
///
/// # Safety
/// `p` is NULL or a valid NUL-terminated string.
pub(crate) unsafe fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// `s` as a C string; an interior NUL (never in names the module builds)
/// truncates it there.
pub(crate) fn cs(s: &str) -> CString {
    let s = s.split('\0').next().unwrap_or_default();
    CString::new(s).unwrap_or_default()
}

/// The GType name of an instance.
///
/// # Safety
/// `obj` is a live GTypeInstance.
pub(crate) unsafe fn type_name(obj: gpointer) -> String {
    unsafe { cstr(g_type_name_from_instance(obj)) }
}

/// The GType names of an instance's type and its ancestors, its own first
/// (`GtkPopoverMenu`, `GtkPopover`, `GtkWidget`, ...).
///
/// # Safety
/// `obj` is a live GTypeInstance.
pub(crate) unsafe fn type_hierarchy(obj: gpointer) -> Vec<String> {
    // GTypeInstance { GTypeClass *g_class }, GTypeClass { GType g_type }.
    let mut t = unsafe { **(obj as *const *const GType) };
    let mut out = Vec::new();
    while t != 0 {
        out.push(unsafe { cstr(g_type_name(t)) });
        t = unsafe { g_type_parent(t) };
    }
    out
}

/// An owned GVariant reference.
pub(crate) struct Variant(Ptr);

impl Variant {
    /// Takes ownership of a full (non-floating) reference.
    ///
    /// # Safety
    /// `p` is NULL or a GVariant the caller owns one reference to.
    pub(crate) unsafe fn take(p: Ptr) -> Option<Self> {
        (!p.is_null()).then(|| Variant(p))
    }

    /// Sinks a newly made (floating) GVariant.
    ///
    /// # Safety
    /// `p` is a GVariant from a `g_variant_new_*` call.
    unsafe fn sink(p: Ptr) -> Self {
        Variant(unsafe { g_variant_ref_sink(p) })
    }

    pub(crate) fn string(s: &str) -> Self {
        unsafe { Self::sink(g_variant_new_string(cs(s).as_ptr())) }
    }

    pub(crate) fn boolean(b: bool) -> Self {
        unsafe { Self::sink(g_variant_new_boolean(b.into())) }
    }

    pub(crate) fn ptr(&self) -> Ptr {
        self.0
    }

    /// The GVariant type string, e.g. `s`, `(ii)`.
    pub(crate) fn type_string(&self) -> String {
        unsafe { cstr(g_variant_get_type_string(self.0)) }
    }

    /// The value of a string-typed variant (`s`, `o`, `g`).
    pub(crate) fn str(&self) -> Option<String> {
        matches!(self.type_string().as_str(), "s" | "o" | "g")
            .then(|| unsafe { cstr(g_variant_get_string(self.0, std::ptr::null_mut())) })
    }

    /// GVariant text format, as `g_variant_print` gives it.
    pub(crate) fn print(&self) -> String {
        unsafe {
            let p = g_variant_print(self.0, 0);
            let s = cstr(p);
            g_free(p.cast());
            s
        }
    }
}

impl Clone for Variant {
    fn clone(&self) -> Self {
        // ref_sink on a non-floating variant is a plain ref.
        Variant(unsafe { g_variant_ref_sink(self.0) })
    }
}

impl Drop for Variant {
    fn drop(&mut self) {
        unsafe { g_variant_unref(self.0) }
    }
}

impl PartialEq for Variant {
    /// Same type and value (`g_variant_equal`).
    fn eq(&self, other: &Self) -> bool {
        self.type_string() == other.type_string()
            && unsafe { g_variant_equal(self.0, other.0) } != 0
    }
}

impl std::fmt::Debug for Variant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.print())
    }
}

/// An owned GObject reference.
pub(crate) struct Obj(gpointer);

impl Obj {
    /// Takes ownership of a full reference.
    ///
    /// # Safety
    /// `p` is NULL or a GObject the caller owns one reference to.
    pub(crate) unsafe fn take(p: gpointer) -> Option<Self> {
        (!p.is_null()).then(|| Obj(p))
    }

    pub(crate) fn ptr(&self) -> gpointer {
        self.0
    }
}

impl Drop for Obj {
    fn drop(&mut self) {
        unsafe { g_object_unref(self.0) }
    }
}

/// Boolean-ish object data under `key` (set to a non-NULL marker or NULL).
///
/// # Safety
/// `obj` is a live GObject.
pub(crate) unsafe fn flag(obj: gpointer, key: &str) -> bool {
    unsafe { !g_object_get_data(obj, cs(key).as_ptr()).is_null() }
}

/// # Safety
/// `obj` is a live GObject.
pub(crate) unsafe fn set_flag(obj: gpointer, key: &str, on: bool) {
    let v: gpointer = if on {
        std::ptr::without_provenance_mut(1)
    } else {
        std::ptr::null_mut()
    };
    unsafe { g_object_set_data(obj, cs(key).as_ptr(), v) }
}

/// Whether `f` is connected to the detailed signal `sig` of `obj` with
/// `data` as its data.
unsafe fn connected(obj: gpointer, sig: &str, f: gpointer, data: gpointer) -> bool {
    let (mut id, mut detail): (c_uint, u32) = (0, 0);
    unsafe {
        // G_TYPE_FROM_INSTANCE: the class's first field is its GType.
        let itype = **(obj as *const *const GType);
        if g_signal_parse_name(cs(sig).as_ptr(), itype, &mut id, &mut detail, 0) == 0 {
            return false;
        }
        let mask =
            G_SIGNAL_MATCH_ID | G_SIGNAL_MATCH_DETAIL | G_SIGNAL_MATCH_FUNC | G_SIGNAL_MATCH_DATA;
        g_signal_handler_find(obj, mask, id, detail, std::ptr::null_mut(), f, data) != 0
    }
}

/// Connects `f` (a C callback of the signal's signature) to the detailed
/// signal `sig`, with no data, unless it is connected there already.
///
/// # Safety
/// `obj` is a live GObject with signal `sig`; `f` has its signature.
pub(crate) unsafe fn connect_once(obj: gpointer, sig: &str, f: gpointer, flags: c_uint) {
    unsafe {
        if !connected(obj, sig, f, std::ptr::null_mut()) {
            g_signal_connect_data(obj, cs(sig).as_ptr(), f, std::ptr::null_mut(), None, flags);
        }
    }
}

/// Connects `f` to the detailed signal `sig` of `obj` with `other` as its
/// data, disconnected automatically when `other` is finalized
/// (`g_signal_connect_object`); nothing if that is connected already.
///
/// # Safety
/// `obj` and `other` are live GObjects; `f` has the signal's signature.
pub(crate) unsafe fn connect_object_once(
    obj: gpointer,
    sig: &str,
    f: gpointer,
    other: gpointer,
    flags: c_uint,
) {
    unsafe {
        if !connected(obj, sig, f, other) {
            g_signal_connect_object(obj, cs(sig).as_ptr(), f, other, flags);
        }
    }
}

/// Runs `f(obj)` once from the main loop at idle priority, holding a
/// reference on `obj` until then.
///
/// # Safety
/// `obj` is a live GObject; `f` takes ownership of nothing.
pub(crate) unsafe fn idle_with(obj: gpointer, f: SourceFunc) {
    unsafe extern "C" fn unref(p: gpointer) {
        unsafe { g_object_unref(p) }
    }
    unsafe {
        g_object_ref(obj);
        g_idle_add_full(G_PRIORITY_DEFAULT_IDLE, f, obj, Some(unref));
    }
}

/// A GWeakRef in a Box, for callback data that must not keep its object
/// alive.
pub(crate) struct Weak(Box<GWeakRef>);

impl Weak {
    /// # Safety
    /// `obj` is a live GObject.
    pub(crate) unsafe fn new(obj: gpointer) -> Self {
        let mut r = Box::new(GWeakRef {
            priv_: std::ptr::null_mut(),
        });
        unsafe { g_weak_ref_init(&mut *r, obj) };
        Weak(r)
    }

    /// A strong reference, if the object is still alive.
    pub(crate) fn get(&mut self) -> Option<Obj> {
        unsafe { Obj::take(g_weak_ref_get(&mut *self.0)) }
    }
}

impl Drop for Weak {
    fn drop(&mut self) {
        unsafe { g_weak_ref_clear(&mut *self.0) }
    }
}

#[cfg(test)]
#[path = "glib_tests.rs"]
mod tests;
