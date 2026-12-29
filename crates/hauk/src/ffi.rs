//! The C that hauk calls. GLib's is linked; that of GNOME Shell, Mutter and
//! libwayland-server is looked up in the process, so that one which has
//! lost a function has hauk do nothing, instead of the shell not starting.

use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_ulong, c_void};
use std::sync::OnceLock;

pub(crate) type Ptr = *mut c_void;

#[repr(C)]
pub(crate) struct WlMessage {
    pub(crate) name: *const c_char,
    pub(crate) signature: *const c_char,
    pub(crate) types: *const *const WlInterface,
}

#[repr(C)]
pub(crate) struct WlInterface {
    pub(crate) name: *const c_char,
    pub(crate) version: c_int,
    pub(crate) method_count: c_int,
    pub(crate) methods: *const WlMessage,
    pub(crate) event_count: c_int,
    pub(crate) events: *const WlMessage,
}

#[repr(C)]
pub(crate) struct WlList {
    pub(crate) prev: *mut WlList,
    pub(crate) next: *mut WlList,
}

#[repr(C)]
pub(crate) struct WlListener {
    pub(crate) link: WlList,
    pub(crate) notify: unsafe extern "C" fn(*mut WlListener, Ptr),
}

pub(crate) type Bind = unsafe extern "C" fn(Ptr, Ptr, u32, u32);
pub(crate) type Destroyed = unsafe extern "C" fn(Ptr);

macro_rules! shell_table {
    ($($field:ident = $name:ident: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        /// What is looked up.
        pub(crate) struct Shell {
            $(pub(crate) $field: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
            pub(crate) surface_interface: *const WlInterface,
        }

        fn find() -> Option<Shell> {
            Some(Shell {
                $($field: unsafe { function(concat!(stringify!($name), "\0"))? },)*
                surface_interface: symbol("wl_surface_interface\0")?.cast(),
            })
        }
    };
}

shell_table! {
    global = shell_global_get: fn() -> Ptr;
    compositor = meta_context_get_wayland_compositor: fn(Ptr) -> Ptr;
    display = meta_wayland_compositor_get_wayland_display: fn(Ptr) -> Ptr;
    window_of = meta_wayland_surface_get_window: fn(Ptr) -> Ptr;
    window_id = meta_window_get_id: fn(Ptr) -> u64;
    global_create = wl_global_create: fn(Ptr, *const WlInterface, c_int, Ptr, Bind) -> Ptr;
    resource_create = wl_resource_create: fn(Ptr, *const WlInterface, c_int, u32) -> Ptr;
    resource_implement = wl_resource_set_implementation: fn(Ptr, *const c_void, Ptr, Option<Destroyed>);
    resource_data = wl_resource_get_user_data: fn(Ptr) -> Ptr;
    resource_version = wl_resource_get_version: fn(Ptr) -> c_int;
    resource_destroy = wl_resource_destroy: fn(Ptr);
    resource_on_destroy = wl_resource_add_destroy_listener: fn(Ptr, *mut WlListener);
    list_remove = wl_list_remove: fn(*mut WlList);
    no_memory = wl_client_post_no_memory: fn(Ptr);
}

// The one pointer is to a constant of libwayland-server's.
unsafe impl Send for Shell {}
unsafe impl Sync for Shell {}

/// Everything, or None in a process that is no GNOME Shell on Wayland as
/// hauk knows it.
pub(crate) fn shell() -> Option<&'static Shell> {
    static SHELL: OnceLock<Option<Shell>> = OnceLock::new();
    SHELL.get_or_init(find).as_ref()
}

fn symbol(name: &str) -> Option<Ptr> {
    debug_assert!(name.ends_with('\0'));
    let p = unsafe { dlsym(std::ptr::null_mut(), name.as_ptr().cast()) };
    (!p.is_null()).then_some(p)
}

/// # Safety
/// `name` (NUL-terminated) is a function of type `T`, if it is there.
unsafe fn function<T: Copy>(name: &str) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<Ptr>()) };
    symbol(name).map(|p| unsafe { std::mem::transmute_copy(&p) })
}

/// A copy of a C string (NULL gives "").
///
/// # Safety
/// `p` is NULL or a NUL-terminated string.
pub(crate) unsafe fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// `s` as a C string, up to a NUL in it.
pub(crate) fn cs(s: &str) -> CString {
    CString::new(s.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

pub(crate) type SourceFunc = unsafe extern "C" fn(Ptr) -> c_int;
pub(crate) type BusReady = unsafe extern "C" fn(Ptr, Ptr, Ptr);
pub(crate) type NameAppeared = unsafe extern "C" fn(Ptr, *const c_char, *const c_char, Ptr);
pub(crate) type NameVanished = unsafe extern "C" fn(Ptr, *const c_char, Ptr);
pub(crate) const G_BUS_TYPE_SESSION: c_int = 2;
pub(crate) const G_DBUS_CALL_FLAGS_NO_AUTO_START: c_int = 1;

unsafe extern "C" {
    pub(crate) fn atexit(f: extern "C" fn()) -> c_int;
    fn dlsym(handle: Ptr, name: *const c_char) -> Ptr;
    pub(crate) fn g_type_module_use(module: Ptr) -> c_int;
    pub(crate) fn g_object_get(o: Ptr, first: *const c_char, ...);
    pub(crate) fn g_object_unref(o: Ptr);
    pub(crate) fn g_signal_connect_data(
        o: Ptr,
        signal: *const c_char,
        f: Ptr,
        data: Ptr,
        destroy: Ptr,
        flags: c_uint,
    ) -> c_ulong;
    pub(crate) fn g_idle_add(f: SourceFunc, data: Ptr) -> c_uint;
    pub(crate) fn g_timeout_add_seconds(seconds: c_uint, f: SourceFunc, data: Ptr) -> c_uint;
    pub(crate) fn g_variant_new_uint32(n: u32) -> Ptr;
    pub(crate) fn g_variant_new_string(s: *const c_char) -> Ptr;
    pub(crate) fn g_variant_new_tuple(children: *const Ptr, n: usize) -> Ptr;
    pub(crate) fn g_bus_get(kind: c_int, cancel: Ptr, ready: BusReady, data: Ptr);
    pub(crate) fn g_bus_get_finish(result: Ptr, error: *mut Ptr) -> Ptr;
    pub(crate) fn g_bus_watch_name_on_connection(
        bus: Ptr,
        name: *const c_char,
        flags: c_int,
        appeared: Option<NameAppeared>,
        vanished: Option<NameVanished>,
        data: Ptr,
        destroy: Ptr,
    ) -> c_uint;
    pub(crate) fn g_dbus_connection_call(
        bus: Ptr,
        to: *const c_char,
        path: *const c_char,
        interface: *const c_char,
        method: *const c_char,
        args: Ptr,
        reply: Ptr,
        flags: c_int,
        ms: c_int,
        cancel: Ptr,
        ready: Option<BusReady>,
        data: Ptr,
    );
}
