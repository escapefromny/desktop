//! KDE's `org_kde_kwin_appmenu_manager`, version 2, by which an app says
//! that a surface's menu is at a D-Bus address:
//!
//! - manager: `create(id, surface)` makes an appmenu, `release()`;
//! - appmenu: `set_address(service_name, object_path)`, `release()`.
//!
//! Everything here is called by libwayland on the shell's main thread. A
//! surface may go before its appmenu does, and either with its app.

use std::cell::RefCell;
use std::ffi::{c_char, c_int, c_void};

use crate::ffi::{Ptr, WlInterface, WlList, WlListener, WlMessage, shell, text};
use crate::{guard, tell, with_menus};

const VERSION: c_int = 2;

/// The two interfaces, kept for as long as the process.
struct Interfaces {
    manager: &'static WlInterface,
    appmenu: &'static WlInterface,
}

fn interfaces(surface: *const WlInterface) -> Interfaces {
    fn leak<T>(t: T) -> &'static T {
        Box::leak(Box::new(t))
    }
    let interface = |name: &'static std::ffi::CStr, methods: &'static [WlMessage; 2]| {
        leak(WlInterface {
            name: name.as_ptr(),
            version: VERSION,
            method_count: 2,
            methods: methods.as_ptr(),
            event_count: 0,
            events: std::ptr::null(),
        })
    };
    let message = |name: &'static std::ffi::CStr,
                   signature: &'static std::ffi::CStr,
                   types: [*const WlInterface; 2]| WlMessage {
        name: name.as_ptr(),
        signature: signature.as_ptr(),
        types: leak(types).as_ptr(),
    };
    let none = [std::ptr::null(); 2];
    let appmenu = interface(
        c"org_kde_kwin_appmenu",
        leak([
            message(c"set_address", c"ss", none),
            message(c"release", c"", none),
        ]),
    );
    let manager = interface(
        c"org_kde_kwin_appmenu_manager",
        leak([
            message(c"create", c"no", [appmenu, surface]),
            message(c"release", c"2", none),
        ]),
    );
    Interfaces { manager, appmenu }
}

type Create = unsafe extern "C" fn(Ptr, Ptr, u32, Ptr);
type SetAddress = unsafe extern "C" fn(Ptr, Ptr, *const c_char, *const c_char);
type Release = unsafe extern "C" fn(Ptr, Ptr);

#[repr(C)]
struct ManagerCalls(Create, Release);
#[repr(C)]
struct AppmenuCalls(SetAddress, Release);

static MANAGER: ManagerCalls = ManagerCalls(create, release);
static APPMENU: AppmenuCalls = AppmenuCalls(set_address, release);

/// An appmenu. `gone` is first, as libwayland gives that back.
#[repr(C)]
struct Appmenu {
    gone: WlListener,
    /// Null once it is gone.
    surface: Ptr,
    /// Its number in `Menus`.
    number: u64,
}

thread_local! {
    /// Those there are.
    static LIVE: RefCell<Vec<*mut Appmenu>> = const { RefCell::new(Vec::new()) };
}

/// Offers it to the apps on `display`. False if that failed.
///
/// # Safety
/// `display` is the shell's `wl_display`, and this its main thread.
pub(crate) unsafe fn offer(display: Ptr) -> bool {
    let Some(shell) = shell() else { return false };
    let interfaces: &'static Interfaces = Box::leak(Box::new(interfaces(shell.surface_interface)));
    let data = std::ptr::from_ref(interfaces).cast_mut().cast();
    !unsafe { (shell.global_create)(display, interfaces.manager, VERSION, data, bind) }.is_null()
}

unsafe extern "C" fn bind(client: Ptr, interfaces: Ptr, version: u32, id: u32) {
    guard("bind", (), || unsafe {
        let Some(shell) = shell() else { return };
        let ours = &*interfaces.cast::<Interfaces>();
        let version = c_int::try_from(version).unwrap_or(VERSION).min(VERSION);
        let manager = (shell.resource_create)(client, ours.manager, version, id);
        if manager.is_null() {
            return (shell.no_memory)(client);
        }
        (shell.resource_implement)(
            manager,
            std::ptr::from_ref(&MANAGER).cast(),
            interfaces,
            None,
        );
    })
}

unsafe extern "C" fn create(client: Ptr, manager: Ptr, id: u32, surface: Ptr) {
    guard("create", (), || unsafe {
        let Some(shell) = shell() else { return };
        let ours = &*(shell.resource_data)(manager).cast::<Interfaces>();
        let resource =
            (shell.resource_create)(client, ours.appmenu, (shell.resource_version)(manager), id);
        if resource.is_null() {
            return (shell.no_memory)(client);
        }
        let none: Ptr = std::ptr::null_mut();
        let appmenu = Box::into_raw(Box::new(Appmenu {
            gone: WlListener {
                link: WlList {
                    prev: none.cast(),
                    next: none.cast(),
                },
                notify: surface_gone,
            },
            surface,
            number: with_menus(|m| m.add()),
        }));
        (shell.resource_on_destroy)(surface, &raw mut (*appmenu).gone);
        LIVE.with_borrow_mut(|l| l.push(appmenu));
        (shell.resource_implement)(
            resource,
            std::ptr::from_ref(&APPMENU).cast::<c_void>(),
            appmenu.cast(),
            Some(appmenu_gone),
        );
        find_window(appmenu);
    })
}

unsafe extern "C" fn set_address(
    _: Ptr,
    resource: Ptr,
    service: *const c_char,
    path: *const c_char,
) {
    guard("set-address", (), || unsafe {
        let Some(shell) = shell() else { return };
        let appmenu = (shell.resource_data)(resource).cast::<Appmenu>();
        find_window(appmenu);
        // An address for no surface is none.
        if !(*appmenu).surface.is_null() {
            let (n, service, path) = ((*appmenu).number, text(service), text(path));
            tell(with_menus(|m| m.address(n, service, path)));
        }
    })
}

unsafe extern "C" fn release(_: Ptr, resource: Ptr) {
    guard("release", (), || {
        if let Some(shell) = shell() {
            unsafe { (shell.resource_destroy)(resource) };
        }
    })
}

/// Before its appmenu.
unsafe extern "C" fn surface_gone(gone: *mut WlListener, _: Ptr) {
    guard("surface-gone", (), || unsafe { forget(gone.cast()) })
}

unsafe extern "C" fn appmenu_gone(resource: Ptr) {
    guard("appmenu-gone", (), || unsafe {
        let Some(shell) = shell() else { return };
        let appmenu = (shell.resource_data)(resource).cast::<Appmenu>();
        forget(appmenu);
        LIVE.with_borrow_mut(|l| l.retain(|a| *a != appmenu));
        drop(Box::from_raw(appmenu));
    })
}

/// Lets go of the surface, once.
///
/// # Safety
/// `appmenu` is one there is.
unsafe fn forget(appmenu: *mut Appmenu) {
    let Some(shell) = shell() else { return };
    unsafe {
        if (*appmenu).surface.is_null() {
            return;
        }
        (*appmenu).surface = std::ptr::null_mut();
        (shell.list_remove)(&raw mut (*appmenu).gone.link);
        let n = (*appmenu).number;
        tell(with_menus(|m| m.remove(n)));
    }
}

/// Looks for the window of `appmenu`.
///
/// # Safety
/// `appmenu` is one there is.
unsafe fn find_window(appmenu: *mut Appmenu) {
    let Some(shell) = shell() else { return };
    unsafe {
        let (surface, n) = ((*appmenu).surface, (*appmenu).number);
        if surface.is_null() {
            return;
        }
        // Mutter keeps its MetaWaylandSurface there.
        let surface = (shell.resource_data)(surface);
        let window = if surface.is_null() {
            std::ptr::null_mut()
        } else {
            (shell.window_of)(surface)
        };
        if window.is_null() {
            return;
        }
        // The extension gives snake a window's number in 32 bits.
        if let Ok(id) = u32::try_from((shell.window_id)(window)) {
            tell(with_menus(|m| m.window(n, id)));
        }
    }
}

/// A window has come: it may be that of some appmenu.
pub(crate) fn find_windows() {
    let live = LIVE.with_borrow(Clone::clone);
    for appmenu in live {
        unsafe { find_window(appmenu) };
    }
}
