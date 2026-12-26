#!/bin/sh
# Proves, with the real cargo, that a Cargo.lock that is stale as committed
# fails every stage of the gate that resolves dependencies (clippy, test,
# no-tokio) and the device tests, and that fmt does not quietly repair it
# first. The stale lock is the drift once committed by accident: the
# `cabbie` package without one of the workspace crates it depends on.
#
# Usage: CARGO=/abs/path/to/cargo sh scripts/test-locked.sh
# `check.sh scripts` runs it on the build host. It works on a copy of the
# workspace under target/; cargo stops while resolving, so nothing builds
# and no test, device test or device is run.
set -u

: "${CARGO:?set CARGO to the absolute path of cargo}"

cd "$(dirname "$0")/.." || exit 2
root=$(pwd -P)
base=$root/target/locked-selftest
W=$base/ws
export CARGO_TARGET_DIR="$base/target"
export CARGO

T=$(mktemp -d "${TMPDIR:-/tmp}/cabbie-locked.XXXXXX") || exit 2
trap 'rm -rf "$T"' EXIT

mkdir -p "$W" || exit 2
rsync -a --no-times --checksum --delete --exclude /target/ --exclude /.git/ "$root/" "$W/" || exit 2

# Drops `cabbie-kvm` from the dependencies of package `cabbie`.
awk '
    /^\[\[package\]\]$/ { in_cabbie = 0 }
    $0 == "name = \"cabbie\"" { in_cabbie = 1 }
    in_cabbie && $0 == " \"cabbie-kvm\"," { dropped = 1; next }
    { print }
    END { if (!dropped) exit 3 }
' "$root/Cargo.lock" >"$T/stale" || { echo "test-locked: cannot make the lock stale" >&2; exit 2; }

# Were cargo ever to build the copy anyway, its device tests are a no-op.
cat >"$W/crates/cabbie-devices/tests/device.rs" <<'EOF2'
//! Placeholder written by scripts/test-locked.sh: no device is touched.

#[test]
fn placeholder() {}
EOF2

pass=0
fail=0
bad() {
    fail=$((fail + 1))
    echo "FAIL: $case_name: $*"
    sed 's/^/    | /' "$T/out"
}
check_that() { if eval "$1"; then pass=$((pass + 1)); else bad "$2"; fi; }

STALE="--locked was passed to prevent this"

# refused NAME CMD...: CMD, run in the copy with the stale lock, fails on
# it and leaves it as it was.
refused() {
    case_name=$1
    shift
    cp "$T/stale" "$W/Cargo.lock" || exit 2
    (cd "$W" && "$@") >"$T/out" 2>&1
    rc=$?
    check_that '[ "$rc" -ne 0 ]' "exit 0 with a stale Cargo.lock"
    check_that 'grep -qF -- "$STALE" "$T/out"' "did not fail on the lock"
    check_that 'cmp -s "$W/Cargo.lock" "$T/stale"' "Cargo.lock was rewritten"
}

refused fmt-then-clippy sh scripts/check.sh fmt clippy
check_that 'grep -qF "==> cargo fmt --check -p " "$T/out"' "fmt did not run first"
refused test sh scripts/check.sh test
refused no-tokio sh scripts/check.sh no-tokio
refused device-tests sh scripts/device-tests.sh

case_name=summary
echo "test-locked: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
