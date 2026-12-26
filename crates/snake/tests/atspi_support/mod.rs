//! Test side of the headless GTK + AT-SPI harness: the harness is
//! `src/harness` (shared with `snake probe-accels`), included here by
//! path; this module adds the fixture apps, the virtual keyboard and the
//! focus helpers, and the opt-in gate.
//!
//! ```text
//! if !atspi_support::enabled() { return; }          // SNAKE_HEADLESS_TESTS=1
//! let Some(mut h) = Harness::start(Display::Shell) else { return };
//! let f = h.spawn_fixture("gtk4");
//! h.shutdown().unwrap();                            // or just drop it
//! ```
#![allow(dead_code)]

pub mod fixture;
// The harness itself lives in the crate (`src/harness`), where
// `snake probe-accels` uses it; the tests include the same files.
#[path = "../../src/harness/mod.rs"]
mod harness;
pub mod keyboard;
pub mod settle;

#[allow(unused_imports)]
pub use fixture::{Fixture, APP_ID, TITLE};
#[allow(unused_imports)]
pub use harness::{a11y, crash, isolation, make_scratch, procs, Display, Harness};

/// The gate for every harness test (design.md): `#[ignore]` plus this.
pub fn enabled() -> bool {
    std::env::var("SNAKE_HEADLESS_TESTS").as_deref() == Ok("1")
}

/// Directory of the fixture apps.
pub fn fixture(name: &str) -> String {
    format!("{}/tests/atspi_support/{name}", env!("CARGO_MANIFEST_DIR"))
}
