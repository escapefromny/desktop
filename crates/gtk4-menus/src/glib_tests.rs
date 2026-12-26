//! GIO-only tests of the wrappers.
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn int32(i: i32) -> Variant {
    unsafe extern "C" {
        fn g_variant_new_int32(i: i32) -> Ptr;
    }
    unsafe { Variant::take(g_variant_ref_sink(g_variant_new_int32(i))).unwrap() }
}

fn action(name: &str) -> Obj {
    unsafe {
        Obj::take(g_simple_action_new_stateful(
            cs(name).as_ptr(),
            std::ptr::null_mut(),
            Variant::boolean(false).ptr(),
        ))
        .unwrap()
    }
}

#[test]
fn variant_helpers() {
    assert_eq!(Variant::string("a").str().as_deref(), Some("a"));
    assert_eq!(int32(3).str(), None);
    assert_eq!(int32(3).print(), "3");
    assert_eq!(Variant::boolean(true).print(), "true");
    assert_eq!(Variant::string("a").clone(), Variant::string("a"));
    assert_ne!(Variant::boolean(true), Variant::boolean(false));
}

/// Regression: taking NULL must not unref NULL (a GLib critical).
#[test]
fn taking_null_emits_no_glib_critical() {
    static CRITICALS: AtomicUsize = AtomicUsize::new(0);
    unsafe extern "C" fn count(
        _domain: *const c_char,
        _level: u32,
        _msg: *const c_char,
        _data: Ptr,
    ) {
        CRITICALS.fetch_add(1, Ordering::SeqCst);
    }
    unsafe extern "C" {
        fn g_log_set_handler(
            domain: *const c_char,
            levels: u32,
            f: unsafe extern "C" fn(*const c_char, u32, *const c_char, Ptr),
            data: Ptr,
        ) -> u32;
    }
    const G_LOG_LEVEL_CRITICAL: u32 = 1 << 3;
    for domain in ["GLib", "GLib-GObject"] {
        unsafe {
            g_log_set_handler(
                cs(domain).as_ptr(),
                G_LOG_LEVEL_CRITICAL,
                count,
                std::ptr::null_mut(),
            )
        };
    }
    unsafe {
        assert!(Obj::take(std::ptr::null_mut()).is_none());
        assert!(Variant::take(std::ptr::null_mut()).is_none());
    }
    assert_eq!(CRITICALS.load(Ordering::SeqCst), 0);
}

static ENABLED: AtomicUsize = AtomicUsize::new(0);
static STATE: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn on_enabled(_a: gpointer, _p: gpointer, _d: gpointer) {
    ENABLED.fetch_add(1, Ordering::SeqCst);
}

unsafe extern "C" fn on_state(_a: gpointer, _p: gpointer, _d: gpointer) {
    STATE.fetch_add(1, Ordering::SeqCst);
}

/// Regression: the "already connected" check must look at the signal and
/// its detail, not only the callback and data (one callback serves
/// notify::sensitive, notify::visible and notify::active).
#[test]
fn connect_once_tells_details_apart_and_connects_each_once() {
    let (a, other) = (action("a"), action("other"));
    let f = on_enabled as gpointer;
    unsafe {
        connect_object_once(a.ptr(), "notify::enabled", f, other.ptr(), 0);
        connect_object_once(a.ptr(), "notify::enabled", f, other.ptr(), 0);
        connect_object_once(a.ptr(), "notify::state", f, other.ptr(), 0);
        connect_once(a.ptr(), "notify::state", on_state as gpointer, 0);
        connect_once(a.ptr(), "notify::state", on_state as gpointer, 0);
        g_simple_action_set_enabled(a.ptr(), 0);
        assert_eq!(
            ENABLED.load(Ordering::SeqCst),
            1,
            "notify::enabled connected once"
        );
        g_simple_action_set_state(a.ptr(), Variant::boolean(true).ptr());
        assert_eq!(
            ENABLED.load(Ordering::SeqCst),
            2,
            "notify::state got its own handler"
        );
        assert_eq!(
            STATE.load(Ordering::SeqCst),
            1,
            "connect_once: once per signal"
        );
        // A bad signal name connects nothing and does not crash.
        assert!(!connected(a.ptr(), "no-such-signal", f, other.ptr()));
    }
    // connect_object: finalizing `other` disconnects its handlers.
    drop(other);
    unsafe { g_simple_action_set_enabled(a.ptr(), 1) };
    assert_eq!(ENABLED.load(Ordering::SeqCst), 2);
}

#[test]
fn weak_refs_follow_the_object() {
    let a = action("w");
    let mut w = unsafe { Weak::new(a.ptr()) };
    assert_eq!(w.get().map(|o| o.ptr()), Some(a.ptr()));
    drop(a);
    assert!(w.get().is_none());
}

#[test]
fn flags_and_cstrings() {
    let a = action("f");
    unsafe {
        assert!(!flag(a.ptr(), "k"));
        set_flag(a.ptr(), "k", true);
        assert!(flag(a.ptr(), "k"));
        set_flag(a.ptr(), "k", false);
        assert!(!flag(a.ptr(), "k"));
        assert_eq!(cstr(std::ptr::null()), "");
        assert_eq!(type_name(a.ptr()), "GSimpleAction");
    }
    assert_eq!(cs("a\0b").as_bytes(), b"a");
    assert_eq!(cs("").as_bytes(), b"");
}

#[test]
fn type_hierarchy_lists_the_type_then_its_ancestors() {
    let a = action("h");
    assert_eq!(
        unsafe { type_hierarchy(a.ptr()) },
        ["GSimpleAction", "GObject"]
    );
    let m = unsafe { Obj::take(g_menu_new()).unwrap() };
    assert_eq!(
        unsafe { type_hierarchy(m.ptr()) },
        ["GMenu", "GMenuModel", "GObject"]
    );
}
