#!/bin/sh
# Proves, with the real cargo, that the `device` test target is wired the way
# scripts/check.sh and scripts/device-tests.sh rely on:
#
#   - a device test with no attribute, and one marked #[ignore], are both
#     run by scripts/device-tests.sh;
#   - neither is built or run by the gate's test stage (`check.sh test`,
#     plain `cargo test --workspace`);
#   - the gate's clippy stage lints the device target, which --all-targets
#     skips because it is `test = false`.
#
# Usage: CARGO=/abs/path/to/cargo sh scripts/test-device-target.sh
# `check.sh scripts` runs it on the build host. It works on a copy of the
# workspace under target/, whose device target is replaced by probe tests
# that only write marker files: they create no device and open nothing
# under /dev. The real device tests never run here.
set -u

: "${CARGO:?set CARGO to the absolute path of cargo}"

cd "$(dirname "$0")/.." || exit 2
root=$(pwd -P)
base=$root/target/device-target-selftest
W=$base/ws
export CARGO_TARGET_DIR="$base/target"
export CARGO

T=$(mktemp -d "${TMPDIR:-/tmp}/cabbie-device-target.XXXXXX") || exit 2
trap 'rm -rf "$T"' EXIT
export CABBIE_SELFTEST_MARKS="$T/marks"

mkdir -p "$W" || exit 2
# By content, with fresh mtimes on what changed, as remote.sh syncs: cargo
# rebuilds by mtime, and the copy's build cache outlives each run.
rsync -a --no-times --checksum --delete --exclude /target/ --exclude /.git/ "$root/" "$W/" || exit 2
device_rs=$W/crates/cabbie-devices/tests/device.rs

pass=0
fail=0
bad() {
    fail=$((fail + 1))
    echo "FAIL: $case_name: $*"
    sed 's/^/    | /' "$T/out"
}
check_that() { if eval "$1"; then pass=$((pass + 1)); else bad "$2"; fi; }

# run NAME CMD...: runs CMD in the copy with fresh markers, output in $T/out.
run() {
    case_name=$1
    shift
    rm -rf "$CABBIE_SELFTEST_MARKS" && mkdir -p "$CABBIE_SELFTEST_MARKS"
    (cd "$W" && "$@") >"$T/out" 2>&1
    rc=$?
}

cat >"$device_rs" <<'EOF'
//! Probe tests written by scripts/test-device-target.sh.

use std::path::Path;

fn mark(name: &str) {
    let dir = std::env::var_os("CABBIE_SELFTEST_MARKS").expect("CABBIE_SELFTEST_MARKS is set");
    std::fs::write(Path::new(&dir).join(name), "ran\n").expect("write the marker");
}

#[test]
fn probe_without_attribute() {
    mark("plain");
}

#[test]
#[ignore = "probe: device-tests must run ignored tests too"]
fn probe_ignored() {
    mark("ignored");
}
EOF

run check-test-stage sh scripts/check.sh test
check_that '[ "$rc" -eq 0 ]' "exit $rc, want 0"
check_that '[ ! -e "$CABBIE_SELFTEST_MARKS/plain" ]' "the gate ran the device test without an attribute"
check_that '[ ! -e "$CABBIE_SELFTEST_MARKS/ignored" ]' "the gate ran the ignored device test"
check_that '! grep -q probe_ "$T/out"' "the gate listed a device test"

run device-tests sh scripts/device-tests.sh
check_that '[ "$rc" -eq 0 ]' "exit $rc, want 0"
check_that '[ -e "$CABBIE_SELFTEST_MARKS/plain" ]' "device-tests did not run the test without an attribute"
check_that '[ -e "$CABBIE_SELFTEST_MARKS/ignored" ]' "device-tests did not run the ignored test"
check_that 'grep -qF "device tests: ok; 2 ran: 2 passed, 0 failed, 0 ignored, 0 filtered out, 0 skipped by the guard" "$T/out"' \
    "missing the ok summary"

cat >"$device_rs" <<'EOF'
//! Probe test written by scripts/test-device-target.sh.

#[test]
fn probe_lint() {
    let v: Vec<u8> = Vec::new();
    let empty = v.len() == 0;
    assert!(empty);
}
EOF

run clippy-lints-device-target sh scripts/check.sh clippy
check_that '[ "$rc" -ne 0 ]' "exit 0: clippy did not lint the device target"
check_that 'grep -qF "length comparison to zero" "$T/out"' "missing the clippy finding in the device target"

case_name=summary
echo "test-device-target: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
