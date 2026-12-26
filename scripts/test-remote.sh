#!/bin/sh
# Tests scripts/remote.sh, scripts/check.sh and scripts/device-tests.sh with
# stub ssh, rsync, hostname and cargo: no host is contacted and the real
# cargo never runs. The stubs and helpers are in scripts/test-remote/lib.sh.
#
# Usage: sh scripts/test-remote.sh
# `check.sh scripts` runs it on the build host.
set -u

cd "$(dirname "$0")/.." || exit 2
root=$(pwd)

. "$root/scripts/test-remote/lib.sh"
. "$root/scripts/test-remote/cases-check.sh"
. "$root/scripts/test-remote/cases-scope.sh"
. "$root/scripts/test-remote/cases-device.sh"
. "$root/scripts/test-remote/cases-lock.sh"
. "$root/scripts/test-remote/cases-sync.sh"

echo "test-remote: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
