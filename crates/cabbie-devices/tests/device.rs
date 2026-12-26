//! Device integration tests (keys.md, Test plan).
//!
//! Every test in this target creates real uinput devices, all named
//! `cabbie-test*`, and follows the convention in
//! `cabbie_devices::linux::device_test`:
//!
//! - the target is `test = false` (see the crate's `Cargo.toml`), so plain
//!   `cargo test` never builds or runs it; tests need no `#[ignore]`, and
//! - each test starts with `if !device_test::enabled() { return; }`, so
//!   running it without `CABBIE_DEVICE_TESTS=1`, or on a host without the
//!   libinput-ignore rule, prints a visible skip instead of touching a device.
//!
//! Nothing here may open, grab or write to any input device other than the
//! `cabbie-test*` devices the test itself created. `just device-tests` runs
//! every test in this target, `#[ignore]`d or not, on buildserver.
//!
//! The tests run cabbie's real serve path (`cabbie_devices::serve`) in test
//! mode: cabbie's outputs are named `<prefix> output keyboard|pointer`, and
//! it opens nothing whose name lacks the test's prefix. Each test has its
//! own prefix, so tests run in parallel without seeing each other's devices,
//! and each checks at the end that none of its devices is left in
//! `/proc/bus/input/devices`.

// The crate root is `tests/device.rs`, so its modules live in
// `tests/device/` (a directory cargo does not treat as a test target).
#[path = "device/child.rs"]
mod child;
#[path = "device/output.rs"]
mod output;
#[path = "device/reported.rs"]
mod reported;
#[path = "device/source.rs"]
mod source;
#[path = "device/support.rs"]
mod support;

#[path = "device/deferred.rs"]
mod deferred;
#[path = "device/fixed.rs"]
mod fixed;
#[path = "device/grab.rs"]
mod grab;
#[path = "device/held.rs"]
mod held;
#[path = "device/lifecycle.rs"]
mod lifecycle;
#[path = "device/queued.rs"]
mod queued;
#[path = "device/unplugged.rs"]
mod unplugged;
