#!/bin/sh
# Runs every device integration test, the `device` test target of
# cabbie-devices, with CABBIE_DEVICE_TESTS=1 and reports how many ran.
#
# Usage: CARGO=/abs/path/to/cargo sh scripts/device-tests.sh
# `just device-tests` (scripts/remote.sh) runs this on buildserver after
# checking that the host has the libinput-ignore udev rule.
#
# The target is `test = false`, so plain `cargo test` never builds or runs
# it; this script selects it by name and passes --include-ignored, so no
# attribute can keep a device test from running. The run fails if cargo
# fails, if no libtest summary is found, if no test ran at all (a dropped
# module or a cfg typo would otherwise pass), or if any test was ignored,
# filtered out or skipped by the runtime guard: each of those is a device
# test that did not run. --locked: a stale Cargo.lock fails, as in the gate.
set -u

: "${CARGO:?set CARGO to the absolute path of cargo}"

SKIP_MARKER="SKIPPED device test"

cd "$(dirname "$0")/.." || exit 2

tmp=$(mktemp -d "${TMPDIR:-/tmp}/cabbie-device-tests.XXXXXX") || exit 2
trap 'rm -rf "$tmp"' EXIT
trap 'exit 130' INT TERM HUP

{
    CABBIE_DEVICE_TESTS=1 "$CARGO" test --locked -p cabbie-devices --test device -- --include-ignored 2>&1
    echo $? >"$tmp/status"
} | tee "$tmp/log"
read -r rc <"$tmp/status" || rc=1

# Sums field $2 of every libtest line matching $1; prints nothing if none.
sum_field() {
    awk -v pat="$1" -v n="$2" '$0 ~ pat { s += $n; found = 1 } END { if (found) print s }' "$tmp/log"
}
ran=$(sum_field '^running [0-9]+ tests?$' 2)
passed=$(sum_field '^test result: ' 4)
failed=$(sum_field '^test result: ' 6)
ignored=$(sum_field '^test result: ' 8)
filtered=$(sum_field '^test result: ' 12)
skipped=$(grep -c "^$SKIP_MARKER " "$tmp/log")

report() {
    echo "device tests: $1"
    case $1 in
        ok*) exit 0 ;;
        *) exit 1 ;;
    esac
}

[ -n "$ran" ] && [ -n "$passed" ] || report "FAILED (exit $rc, no libtest summary found)"
counts="$ran ran: $passed passed, $failed failed, $ignored ignored, $filtered filtered out, $skipped skipped by the guard"
[ "$rc" -eq 0 ] || report "FAILED (exit $rc); $counts"
[ "$ran" -gt 0 ] || report "FAILED: no device test ran; $counts"
[ "$ignored" -eq 0 ] && [ "$filtered" -eq 0 ] && [ "$skipped" -eq 0 ] ||
    report "FAILED: not every device test ran; $counts"
report "ok; $counts"
