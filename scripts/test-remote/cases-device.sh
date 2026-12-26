# `remote.sh device-tests` and scripts/device-tests.sh.
# Sourced by scripts/test-remote.sh after lib.sh.

DEVICE_CMD="cargo test --locked -p cabbie-devices --test device -- --include-ignored"

setup device-no-rule && go device-tests
expect_rc 0
has "==> device-tests on alpha: skipped: /etc/udev/rules.d/71-cabbie-test-ignore.rules does not exist on alpha"
not_called "rsync"
not_called "cargo"
absent "$D"
absent "$D.lock"

setup device-two && echo rule >"$T/rule" && go device-tests
expect_rc 0
has "device tests: ok; 2 ran: 2 passed, 0 failed, 0 ignored, 0 filtered out, 0 skipped by the guard"
has "==> device-tests on alpha: ok"
called "rsync alpha:$D/"
called "$DEVICE_CMD"
calls_count "cargo " 1
absent "$D.lock"

# No test ran at all (a dropped `mod`, a cfg or feature typo): every device
# test is missing, so the run fails however clean the summary looks.
setup device-zero && echo rule >"$T/rule" && export STUB_DEVICE=zero && go device-tests
expect_rc 1
has "running 0 tests"
has "device tests: FAILED: no device test ran; 0 ran: 0 passed, 0 failed, 0 ignored, 0 filtered out, 0 skipped by the guard"
has "==> device-tests on alpha: FAILED: device tests"
absent "$D.lock"

setup device-guard-skip && echo rule >"$T/rule" && export STUB_DEVICE=guardskip && go device-tests
expect_rc 1
has "SKIPPED device test a:"
has "device tests: FAILED: not every device test ran; 1 ran: 1 passed, 0 failed, 0 ignored, 0 filtered out, 1 skipped by the guard"
has "==> device-tests on alpha: FAILED: device tests"
absent "$D.lock"

setup device-ignored && echo rule >"$T/rule" && export STUB_DEVICE=ignored && go device-tests
expect_rc 1
has "device tests: FAILED: not every device test ran; 2 ran: 1 passed, 0 failed, 1 ignored, 0 filtered out, 0 skipped by the guard"

setup device-filtered && echo rule >"$T/rule" && export STUB_DEVICE=filtered && go device-tests
expect_rc 1
has "device tests: FAILED: not every device test ran; 1 ran: 1 passed, 0 failed, 0 ignored, 1 filtered out, 0 skipped by the guard"

setup device-fail && echo rule >"$T/rule" && export STUB_DEVICE=fail && go device-tests
expect_rc 1
has "device tests: FAILED (exit 101); 2 ran: 1 passed, 1 failed, 0 ignored, 0 filtered out, 0 skipped by the guard"
has "==> device-tests on alpha: FAILED: device tests"

setup device-nobuild && echo rule >"$T/rule" && export STUB_DEVICE=nobuild && go device-tests
expect_rc 1
has "could not compile"
has "device tests: FAILED (exit 101, no libtest summary found)"

setup device-probe-down && export STUB_DOWN=1 && go device-tests
expect_rc 1
has "FAILED: could not check for /etc/udev/rules.d/71-cabbie-test-ignore.rules"
not_called "rsync"

setup device-probe-garbage && export STUB_PROBE="maybe" && go device-tests
expect_rc 1
has "FAILED: unexpected answer checking for /etc/udev/rules.d/71-cabbie-test-ignore.rules: 'maybe'"
not_called "rsync"

setup device-rsync-fails && echo rule >"$T/rule" && export STUB_RSYNC_FAIL=1 && go device-tests
expect_rc 1
has "FAILED: rsync"
not_called "cargo"
absent "$D.lock"

# device-tests.sh on its own: without the env var set by itself it would
# not run; it always sets CABBIE_DEVICE_TESTS=1 for cargo.
setup device-script-sets-env
(cd "$W" && env -u CABBIE_DEVICE_TESTS PATH="$T/bin:$PATH" CARGO="$T/bin/cargo" sh scripts/device-tests.sh) >"$T/out" 2>&1
rc=$?
expect_rc 0
has "device tests: ok; 2 ran"

setup device-script-no-cargo
(cd "$W" && env -u CARGO sh scripts/device-tests.sh) >"$T/out" 2>&1
rc=$?
[ "$rc" -ne 0 ] && ok || bad "exit 0 without CARGO"
has "set CARGO to the absolute path of cargo"
