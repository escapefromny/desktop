//! Hauk stays outside and tells Snake where to go.
//!
//! On Wayland an app says where a window's menu is through a protocol of
//! KDE's, which GNOME does not have. Chrome, Electron and Qt offer their
//! menus only to a desktop that has it. Hauk adds it to GNOME Shell, and
//! passes on to snake what the apps say. That is all it does, as whatever
//! goes wrong here ends the session: snake reads the menus.
//!
//! The extension has GIO load it as a module into the shell (`gate` says
//! when it does not start). It stays until the session ends, as Wayland has
//! no safe way to take back what apps may be using.

// FFI into the shell: the pure modules (gate, menus) deny it again.
#![allow(unsafe_code)]

mod ffi;
mod gate;
mod menus;
mod protocol;

use std::ffi::{OsString, c_char, c_int};
use std::fmt::Arguments;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use ffi::*;
use gate::Decision;
use menus::{Menus, Said};

const SNAKE: &str = "com.escapefromny.snake";
const SNAKE_PATH: &str = "/com/escapefromny/snake";
const SNAKE_WINDOWS: &str = "com.escapefromny.snake.Windows";

static MENUS: Mutex<Menus> = Mutex::new(Menus::new());
/// The session bus, while there is a snake on it. Kept for good.
static BUS: AtomicUsize = AtomicUsize::new(0);
/// Says that hauk has just started (`gate`).
static MARK: OnceLock<PathBuf> = OnceLock::new();

fn with_menus<R>(f: impl FnOnce(&mut Menus) -> R) -> R {
    f(&mut MENUS.lock().unwrap_or_else(|e| e.into_inner()))
}

/// To the shell's log.
fn log(args: Arguments<'_>) {
    let _ = std::io::stderr().write_all(format!("[hauk] {args}\n").as_bytes());
}

/// Runs what C called. A panic ends here, not in C, where it would end the
/// session. `EFNY_HAUK_PANIC=<name>` has that one panic, for the test.
fn guard<R>(name: &str, default: R, f: impl FnOnce() -> R) -> R {
    static ON_PURPOSE: OnceLock<Option<OsString>> = OnceLock::new();
    let run = || {
        if ON_PURPOSE
            .get_or_init(|| std::env::var_os("EFNY_HAUK_PANIC"))
            .as_ref()
            .is_some_and(|v| v == name)
        {
            panic!("on purpose");
        }
        f()
    };
    catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|_| {
        log(format_args!("PANIC caught in {name}"));
        default
    })
}

/// GIO's module entry point.
///
/// # Safety
/// `module` is a GTypeModule, and this the main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn g_io_module_load(module: Ptr) {
    guard("load", (), || {
        static LOADED: AtomicBool = AtomicBool::new(false);
        // In any other process, such as one that has the directory in
        // GIO_EXTRA_MODULES, nothing.
        if shell().is_none() || LOADED.swap(true, Ordering::SeqCst) {
            return;
        }
        match gate::decide(|k| std::env::var_os(k)) {
            Decision::Start(mark) => {
                // GIO would unload it.
                unsafe { g_type_module_use(module) };
                start();
                if mark.is_some_and(|m| MARK.set(m).is_ok()) {
                    unsafe {
                        g_timeout_add_seconds(gate::TRIAL_SECONDS, went_well, std::ptr::null_mut());
                        atexit(logged_out);
                    }
                }
            }
            Decision::TurnedOff => log(format_args!("turned off")),
            Decision::SitOut => log(format_args!(
                "the last session ended as this started: not this time"
            )),
        }
    })
}

/// GIO's module exit point.
#[unsafe(no_mangle)]
pub extern "C" fn g_io_module_unload(_: Ptr) {}

unsafe extern "C" fn went_well(_: Ptr) -> c_int {
    guard("went-well", 0, || {
        unmark();
        0
    })
}

/// The session ended in order, however soon.
extern "C" fn logged_out() {
    guard("logged-out", (), unmark)
}

fn unmark() {
    if let Some(mark) = MARK.get() {
        let _ = std::fs::remove_file(mark);
    }
}

fn start() {
    let Some(shell) = shell() else { return };
    let none: Ptr = std::ptr::null_mut();
    unsafe {
        let global = (shell.global)();
        let (mut context, mut display) = (none, none);
        let end: *const c_char = std::ptr::null();
        g_object_get(
            global,
            c"context".as_ptr(),
            &raw mut context,
            c"display".as_ptr(),
            &raw mut display,
            end,
        );
        let compositor = if context.is_null() {
            none
        } else {
            (shell.compositor)(context)
        };
        let wayland = if compositor.is_null() {
            none
        } else {
            (shell.display)(compositor)
        };
        if wayland.is_null() || display.is_null() || !protocol::offer(wayland) {
            log(format_args!("this shell cannot be told of menus"));
        } else {
            let created: unsafe extern "C" fn(Ptr, Ptr, Ptr) = window_created;
            g_signal_connect_data(
                display,
                c"window-created".as_ptr(),
                created as Ptr,
                none,
                none,
                0,
            );
            g_bus_get(G_BUS_TYPE_SESSION, none, on_bus, none);
            log(format_args!("{} is on the wall", env!("CARGO_PKG_VERSION")));
        }
        for object in [context, display] {
            if !object.is_null() {
                g_object_unref(object);
            }
        }
    }
}

unsafe extern "C" fn window_created(_: Ptr, _: Ptr, _: Ptr) {
    // Its surface does not know it yet.
    guard("window-created", (), || unsafe {
        g_idle_add(windows_there, std::ptr::null_mut());
    })
}

unsafe extern "C" fn windows_there(_: Ptr) -> c_int {
    guard("windows-there", 0, || {
        protocol::find_windows();
        0
    })
}

unsafe extern "C" fn on_bus(_: Ptr, result: Ptr, _: Ptr) {
    guard("bus", (), || unsafe {
        let none: Ptr = std::ptr::null_mut();
        let bus = g_bus_get_finish(result, std::ptr::null_mut());
        if bus.is_null() {
            return log(format_args!("no session bus"));
        }
        g_bus_watch_name_on_connection(
            bus,
            cs(SNAKE).as_ptr(),
            0,
            Some(snake_there),
            Some(snake_gone),
            none,
            none,
        );
    })
}

/// Snake has started: it knows nothing yet.
unsafe extern "C" fn snake_there(bus: Ptr, _: *const c_char, _: *const c_char, _: Ptr) {
    guard("snake-there", (), || {
        BUS.store(bus as usize, Ordering::SeqCst);
        tell(with_menus(|m| m.everything()));
    })
}

unsafe extern "C" fn snake_gone(_: Ptr, _: *const c_char, _: Ptr) {
    guard("snake-gone", (), || BUS.store(0, Ordering::SeqCst))
}

/// Tells snake, if there is one; it does not wait for it.
fn tell(said: impl IntoIterator<Item = Said>) {
    said.into_iter().for_each(tell_one);
}

fn tell_one(
    Said {
        window,
        service,
        path,
    }: Said,
) {
    let bus = BUS.load(Ordering::SeqCst) as Ptr;
    if bus.is_null() {
        return;
    }
    let none: Ptr = std::ptr::null_mut();
    unsafe {
        // As text: GLib ends the process over an object path that is none.
        let args = [
            g_variant_new_uint32(window),
            g_variant_new_string(cs(&service).as_ptr()),
            g_variant_new_string(cs(&path).as_ptr()),
        ];
        let args = g_variant_new_tuple(args.as_ptr(), args.len());
        let (name, at, windows, method) = (
            cs(SNAKE),
            cs(SNAKE_PATH),
            cs(SNAKE_WINDOWS),
            cs("SetWindowMenu"),
        );
        g_dbus_connection_call(
            bus,
            name.as_ptr(),
            at.as_ptr(),
            windows.as_ptr(),
            method.as_ptr(),
            args,
            none,
            G_DBUS_CALL_FLAGS_NO_AUTO_START,
            2000,
            none,
            None,
            none,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn does_nothing_in_a_process_that_is_no_shell() {
        assert!(shell().is_none());
        unsafe { g_io_module_load(std::ptr::null_mut()) };
    }

    #[test]
    fn a_panic_ends_in_the_guard() {
        assert_eq!(guard("a", 1, || panic!("no")), 1);
        assert_eq!(guard("a", 1, || 2), 2);
    }
}
