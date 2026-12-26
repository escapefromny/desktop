//! `guard`: every extern "C" entry and every GLib callback runs inside it,
//! so a panic is logged and swallowed, never unwound into C.
//!
//! `EFNY_GTK4_MENUS_PANIC=<guard name>` makes that guard panic on purpose,
//! the negative control that proves the catch (off unless set; for tests
//! and debugging only). Guard names are kebab-case, e.g. `g-io-module-load`,
//! `window-added`, `map`, `items-changed`, `proxy-activate`.
#![deny(unsafe_code)]

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;

use crate::log::log;

/// The environment variable of the panic knob.
pub(crate) const PANIC_ENV: &str = "EFNY_GTK4_MENUS_PANIC";

/// Every guard's name: the values the panic knob takes. A unit test checks
/// that this is exactly the set of names the sources pass to `guard` and
/// that README.md lists each; the integration test of the knob
/// (tests/fixture_panic.rs) reads this list.
pub(crate) const GUARDS: &[&str] = &[
    "g-io-module-load",
    "g-io-module-unload",
    "late-startup",
    "window-added",
    "existing-windows",
    "map",
    "active-window",
    "menubar-notify",
    "show-menubar-notify",
    "idle-refresh",
    "items-changed",
    "menu-model-notify",
    "popover-map",
    "visible-child-notify",
    "proxy-activate",
    "proxy-change-state",
    "mirror-notify",
    "property-notify",
    "free-target",
];

fn panic_knob() -> Option<&'static str> {
    static KNOB: OnceLock<Option<String>> = OnceLock::new();
    KNOB.get_or_init(|| {
        let knob = std::env::var(PANIC_ENV).ok().filter(|v| !v.is_empty())?;
        if !GUARDS.contains(&knob.as_str()) {
            log!("{PANIC_ENV}={knob}: no such guard");
        }
        Some(knob)
    })
    .as_deref()
}

/// Runs `f`; a panic is logged and `default` returned instead.
pub(crate) fn guard<R>(name: &str, default: R, f: impl FnOnce() -> R) -> R {
    guard_with(panic_knob(), name, default, f)
}

/// `guard` with the knob given (testable without the environment).
pub(crate) fn guard_with<R>(
    knob: Option<&str>,
    name: &str,
    default: R,
    f: impl FnOnce() -> R,
) -> R {
    let run = AssertUnwindSafe(|| {
        if knob == Some(name) {
            panic!("{PANIC_ENV}={name}");
        }
        f()
    });
    match catch_unwind(run) {
        Ok(r) => r,
        Err(e) => {
            let msg = e
                .downcast_ref::<&str>()
                .map(|s| (*s).to_string())
                .or_else(|| e.downcast_ref::<String>().cloned())
                .unwrap_or_default();
            log!("PANIC caught in {name}: {msg}");
            default
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_the_result_through() {
        assert_eq!(guard_with(None, "a", 0, || 7), 7);
        assert_eq!(
            guard_with(Some("b"), "a", 0, || 7),
            7,
            "another guard's knob"
        );
    }

    #[test]
    fn a_panic_returns_the_default() {
        assert_eq!(guard_with(None, "a", 3, || panic!("boom")), 3);
        let s: String = guard_with(None, "a", "dflt".into(), || {
            std::panic::panic_any(String::from("owned"))
        });
        assert_eq!(s, "dflt");
        assert_eq!(guard_with(None, "a", 1, || std::panic::panic_any(42u8)), 1);
    }

    #[test]
    fn the_knob_panics_only_its_own_guard_and_skips_the_body() {
        let mut ran = false;
        assert_eq!(
            guard_with(Some("map"), "map", -1, || {
                ran = true;
                5
            }),
            -1
        );
        assert!(!ran);
    }

    /// The names passed to `guard("…"` in `src/`.
    fn guard_calls() -> std::collections::BTreeSet<String> {
        fn visit(dir: &std::path::Path, out: &mut std::collections::BTreeSet<String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    visit(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let src = std::fs::read_to_string(&p).unwrap();
                    for part in src.split("guard(\"").skip(1) {
                        out.insert(part.split('"').next().unwrap().to_string());
                    }
                }
            }
        }
        let mut out = std::collections::BTreeSet::new();
        visit(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut out,
        );
        out
    }

    #[test]
    fn the_guard_list_is_every_guard_in_the_sources_and_in_the_readme() {
        let listed: std::collections::BTreeSet<String> =
            GUARDS.iter().map(|g| g.to_string()).collect();
        assert_eq!(listed.len(), GUARDS.len(), "no name twice");
        let mut used = guard_calls();
        // This file's own tests call `guard_with`, and these docs say
        // `guard("…"`: neither is a guard.
        used.remove("…");
        assert_eq!(used, listed);
        let readme =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap();
        for g in GUARDS {
            assert!(readme.contains(&format!("`{g}`")), "README lists {g}");
        }
    }

    #[test]
    fn nested_guards_contain_the_inner_panic() {
        let outer = guard_with(None, "outer", 0, || {
            guard_with(Some("inner"), "inner", 10, || 1) + 1
        });
        assert_eq!(outer, 11);
    }
}
