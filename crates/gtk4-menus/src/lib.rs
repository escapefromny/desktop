//! gtk4-menus: a GIO module that, loaded into a GTK 4 app through
//! `GIO_EXTRA_MODULES`, exports the app's own menus (its main menu and the
//! GtkMenuButtons in its header bars and toolbars) as its GtkApplication
//! menubar, with the in-window menubar hidden. GTK then announces the menubar's object path to Mutter
//! at realize, and snake reads it as an exported GMenuModel.
//!
//! What happens in a process, in order:
//!
//! 1. The gate (gate.rs, condition C-c), before anything else: the kill
//!    switch (`EFNY_GTK4_MENUS=0`, or the file
//!    `$XDG_CONFIG_HOME/escapefromny/gtk4-menus.disabled`) and the denylist
//!    of session daemons (gnome-shell, gsd-*, portals, gnome-shell's GJS
//!    services, ...). A process that does not pass gets nothing else: no
//!    dlsym, no hook, no resident pin (GIO unloads the module again).
//! 2. The module pins itself resident (RTLD_NODELETE) and looks for GTK 4
//!    by dlsym (gtk.rs). Without it, one more look at GApplication startup
//!    (GJS/PyGObject load GTK 4 late); a GTK 3 or GIO-only process stays
//!    inert.
//! 3. hooks.rs: at the first `window-added` of a GtkApplicationWindow,
//!    before it realizes (a menubar set after realize never reaches
//!    Mutter), the module sets an empty menubar on the app and
//!    show-menubar FALSE on its windows. An app that set its own menubar
//!    is left alone. Windows that exist at load are taken too.
//! 4. export.rs: after the window maps, the menubar is filled from its
//!    menus (select.rs picks them, scan.rs, model.rs): one top-level item
//!    per distinct source model, labelled (labels.rs), marked
//!    `x-efny-source` = `gtk4-menus <version>` (P2-2), the primary menu
//!    also `x-efny-role` = `app` (P2-3), one without a label `x-efny-role`
//!    = `untitled` (F1). Refilled on the sources' items-changed.
//! 5. proxy.rs: actions D-Bus cannot reach get `win.efny.<action>` proxies.
//!
//! Loading: eager (no giomodule.cache in the module's directory) is the
//! supported mode. The module exports no `g_io_module_query`, so
//! gio-querymodules never lists it in a cache and GIO always loads it at
//! the first extension-point lookup, which every GTK 4 app does before its
//! first window (a stale cache can then never turn it lazy-but-late).
//!
//! Knobs (environment of the app):
//! - `EFNY_GTK4_MENUS=0`: kill switch (as is the file above).
//! - `EFNY_GTK4_MENUS_LOG=stderr|<file>`: log (log.rs); silent otherwise.
//! - `EFNY_GTK4_MENUS_PANIC=<guard>`: test-only negative control (guard.rs).
//!
//! Every extern "C" entry and every GLib callback runs inside
//! `guard::guard` (catch_unwind).
//!
//! Limitation (P2-4): a proxy of a widget action in an inserted action
//! group is stateless until the app has built that popover once; the
//! module never builds popovers itself (proxy.rs). See README.md.

// FFI into GLib, GObject, GIO and (by dlsym) GTK: the crate allows
// unsafe_code; the pure modules (gate, log, guard, labels, actions,
// select) deny it again.
#![allow(unsafe_code)]

mod actions;
mod buttons;
mod export;
mod ffi;
mod gate;
mod glib;
mod gtk;
mod guard;
mod hooks;
mod labels;
mod log;
mod model;
mod propstate;
mod proxy;
mod scan;
mod select;
mod triggers;
mod window;

use std::sync::atomic::{AtomicU8, Ordering};

use ffi::{DlInfo, RTLD_NODELETE, RTLD_NOLOAD, RTLD_NOW, dladdr, dlopen, gpointer};
use guard::guard;
use log::log;

/// The provenance marker on every top-level item (P2-2).
pub(crate) const SOURCE_MARK: &str = concat!("gtk4-menus ", env!("CARGO_PKG_VERSION"));

const NOT_LOADED: u8 = 0;
const INERT: u8 = 1;
const ACTIVE: u8 = 2;

/// What the first load decided (GIO calls load again only after unload).
static STATE: AtomicU8 = AtomicU8::new(NOT_LOADED);

/// GIO's module entry point.
#[unsafe(no_mangle)]
pub extern "C" fn g_io_module_load(_module: gpointer) {
    guard("g-io-module-load", (), load)
}

/// GIO's module exit point: GIO calls it before it dlcloses the module; an
/// active module stays mapped (RTLD_NODELETE), an inert one goes.
#[unsafe(no_mangle)]
pub extern "C" fn g_io_module_unload(_module: gpointer) {
    guard("g-io-module-unload", (), || {
        if STATE.load(Ordering::SeqCst) == ACTIVE {
            log!("g_io_module_unload (the module stays resident)");
        }
    })
}

fn load() {
    if STATE.load(Ordering::SeqCst) != NOT_LOADED {
        return;
    }
    // C-c: the gate first, before any dlsym, hook or GLib type lookup.
    let identity = gate::read_identity();
    let decision = gate::decide(&|k| std::env::var_os(k), &|p| p.exists(), identity.as_ref());
    let exe = identity
        .as_ref()
        .map(|i| i.exe.display().to_string())
        .unwrap_or_default();
    if decision != gate::Decision::Run {
        STATE.store(INERT, Ordering::SeqCst);
        log!("inert: {decision:?} (exe {exe})");
        return;
    }
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    log!("{SOURCE_MARK} {profile} build loaded (exe {exe})");
    activate(
        make_resident,
        |state| STATE.store(state, Ordering::SeqCst),
        || match gtk::gtk() {
            Some(_) => hooks::install(),
            None => hooks::install_late(),
        },
    );
}

/// After the gate let the process through: pins the module (`pin`), sets
/// the state (`set`): ACTIVE only once pinned, since GIO dlcloses an
/// unpinned module after load, and only then starts it (`start`: dlsym
/// and hooks).
fn activate(pin: impl FnOnce() -> bool, set: impl FnOnce(u8), start: impl FnOnce()) {
    if !pin() {
        set(INERT);
        log!("could not pin the module resident: inert");
        return;
    }
    set(ACTIVE);
    start();
}

/// GIO unloads (g_type_module_unuse → g_module_close) a module that
/// registers no GType, and this one registers none; re-opening itself with
/// RTLD_NODELETE keeps its code mapped for the hooks it installs.
fn make_resident() -> bool {
    let mut info = DlInfo {
        dli_fname: std::ptr::null(),
        dli_fbase: std::ptr::null_mut(),
        dli_sname: std::ptr::null(),
        dli_saddr: std::ptr::null_mut(),
    };
    unsafe {
        if dladdr(make_resident as *const std::ffi::c_void, &mut info) == 0
            || info.dli_fname.is_null()
        {
            return false;
        }
        !dlopen(info.dli_fname, RTLD_NOW | RTLD_NOLOAD | RTLD_NODELETE).is_null()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `activate` and returns the states set, in order, and whether
    /// `start` ran, with the state set before it.
    fn run(pinned: bool) -> (Vec<u8>, Option<Vec<u8>>) {
        let set = std::cell::RefCell::new(Vec::new());
        let mut started = None;
        activate(
            || pinned,
            |s| set.borrow_mut().push(s),
            || started = Some(set.borrow().clone()),
        );
        (set.into_inner(), started)
    }

    #[test]
    fn a_failed_pin_leaves_the_module_inert_and_starts_nothing() {
        assert_eq!(run(false), (vec![INERT], None));
    }

    #[test]
    fn a_pinned_module_is_active_before_it_starts() {
        assert_eq!(run(true), (vec![ACTIVE], Some(vec![ACTIVE])));
    }
}
