//! The runtime guard for device integration tests.
//!
//! Device integration tests (keys.md, Test plan) create real uinput devices,
//! so they must never run by accident. Two locks keep them from doing so:
//!
//! 1. Every device test lives in the `device` integration-test target
//!    (`crates/cabbie-devices/tests/device.rs` and its submodules). The
//!    target is declared `test = false` in the crate's `Cargo.toml`, so plain
//!    `cargo test` never builds or runs it, whatever attributes a test has.
//!    Device tests need no `#[ignore]`.
//! 2. Its first statement is `if !device_test::enabled() { return; }`. The
//!    guard lets the test proceed only when `CABBIE_DEVICE_TESTS=1` is set
//!    and [`IGNORE_RULE`] exists on this host. Otherwise it writes a line
//!    starting with [`SKIP_MARKER`] straight to stderr (bypassing libtest's
//!    output capture, so the skip is visible even when the test reports
//!    `ok`) and the test returns.
//!
//! `just device-tests` runs `cargo test -p cabbie-devices --test device --
//! --include-ignored` with `CABBIE_DEVICE_TESTS=1`, only on hosts that have
//! the rule, and fails if any test was ignored, filtered out or skipped by
//! the guard there: every test in the target must run.
//!
//! ```no_run
//! use cabbie_devices::linux::device_test;
//!
//! #[test]
//! fn grabs_a_test_keyboard() {
//!     if !device_test::enabled() {
//!         return;
//!     }
//!     // Create only devices named `cabbie-test*`.
//! }
//! ```
//!
//! Device tests create only uinput devices whose names start with
//! [`DEVICE_NAME_PREFIX`], and never open, grab or write to any other input
//! device.

use std::ffi::OsStr;
use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Environment variable that must be exactly `1` for device tests to run.
pub const ENV_VAR: &str = "CABBIE_DEVICE_TESTS";

/// udev rule that tells libinput to ignore `cabbie-test*` devices. Device
/// tests run only on hosts that have it.
pub const IGNORE_RULE: &str = "/etc/udev/rules.d/71-cabbie-test-ignore.rules";

/// Name prefix of every device a device test may create.
pub const DEVICE_NAME_PREFIX: &str = "cabbie-test";

/// Start of the stderr line written when a device test is skipped.
/// `just device-tests` counts lines starting with it.
pub const SKIP_MARKER: &str = "SKIPPED device test";

/// Why a device test may not run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Skip {
    /// [`ENV_VAR`] is not set.
    EnvUnset,
    /// [`ENV_VAR`] is set to something other than `1`.
    EnvNotOne(String),
    /// The libinput-ignore rule is not present at this path.
    RuleMissing(PathBuf),
}

impl fmt::Display for Skip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Skip::EnvUnset => write!(f, "{ENV_VAR} is not set"),
            Skip::EnvNotOne(value) => write!(f, "{ENV_VAR} is {value:?}, not \"1\""),
            Skip::RuleMissing(path) => write!(f, "{} does not exist", path.display()),
        }
    }
}

/// Decides whether a device test may run, given the value of [`ENV_VAR`]
/// and the path of the ignore rule. The env var is checked first, so an
/// unset variable never touches the filesystem.
pub fn check(env: Option<&OsStr>, rule: &Path) -> Result<(), Skip> {
    match env {
        None => return Err(Skip::EnvUnset),
        Some(value) if value != "1" => {
            return Err(Skip::EnvNotOne(value.to_string_lossy().into_owned()));
        }
        Some(_) => {}
    }
    if rule.is_file() {
        Ok(())
    } else {
        Err(Skip::RuleMissing(rule.to_path_buf()))
    }
}

/// Writes the skip line for `test` to `out`.
pub fn report_skip(out: &mut impl Write, test: &str, skip: &Skip) -> io::Result<()> {
    writeln!(out, "{SKIP_MARKER} {test}: {skip}")
}

/// Reports whether the calling device test may run on this host. When it
/// may not, writes the skip line for the current test (libtest names the
/// test thread after the test) directly to stderr and returns `false`.
pub fn enabled() -> bool {
    let env = std::env::var_os(ENV_VAR);
    match check(env.as_deref(), Path::new(IGNORE_RULE)) {
        Ok(()) => true,
        Err(skip) => {
            let thread = std::thread::current();
            let test = thread.name().unwrap_or("<unnamed>");
            // Nothing useful can be done if stderr is gone; the test still
            // must not run.
            let _ = report_skip(&mut io::stderr().lock(), test, &skip);
            false
        }
    }
}

#[cfg(test)]
mod tests;
