# The remote-dir lock in remote.sh. Sourced by scripts/test-remote.sh after
# lib.sh. Concurrency cases hold one run inside the fake cargo (STUB_HANG)
# and release it explicitly; no case relies on timing.

# Taken for the run, gone afterwards, on success and on every failure after
# it was taken.
setup lock-released-after-ok && go check
expect_rc 0
has "==> lock alpha:$D.lock"
absent "$D.lock"

for case in test:STUB_FAIL rsync:STUB_RSYNC_FAIL; do
    setup "lock-released-after-${case%%:*}-failure"
    export "${case#*:}=${case%%:*}"
    go check
    expect_rc 1
    absent "$D.lock"
    lacks "warning:"
done

setup lock-released-after-prepare-refusal
mkdir -p "$D" && echo keep >"$D/precious"
go check
expect_rc 1
has "FAILED: prepare"
absent "$D.lock"

# A held lock refuses the run before anything is synced or built, and is
# left alone.
setup lock-held-refuses
mkdir -p "$D.lock" && echo "pid 1 on elsewhere, workspace /x, since then" >"$D.lock/owner"
go check
expect_rc 1
has "error: $D.lock is held by another run: pid 1 on elsewhere, workspace /x, since then"
has "error: remove $D.lock only if no run is using $D"
has "==> check on alpha: FAILED: lock held"
not_called "rsync"
not_called "cargo"
[ "$(cat "$D.lock/owner")" = "pid 1 on elsewhere, workspace /x, since then" ] && ok || bad "lock owner changed"
absent "$D"

setup lock-held-without-owner
mkdir -p "$D.lock"
go device-tests
expect_rc 0
has "skipped:"
echo rule >"$T/rule"
go device-tests
expect_rc 1
has "is held by another run: owner unknown"
exists "$D.lock"

setup lock-not-a-dir-parent
mkdir -p "$T/remote/a" && echo x >"$T/remote/a/cabbie.lock"
go check
expect_rc 1
has "FAILED: lock held"
not_called "rsync"

# Two concurrent runs on one remote dir: the second is refused while the
# first is still testing, and the first's tree is untouched.
setup lock-concurrent
export STUB_HANG=test
go_bg check
wait_started
unset STUB_HANG
echo second >"$W/README.md"
go check
expect_rc 1
has "is held by another run: pid $pid_bg on testbox, workspace $W"
calls_count "rsync " 2  # the first run's: the workspace and the configs repo
[ "$(cat "$D/README.md")" = marker ] && ok || bad "the second run changed the first run's tree"
release_bg
rc=$rc_bg
cp "$T/out_bg" "$T/out"
expect_rc 0
has "==> check on alpha: ok"
absent "$D.lock"

# Separate checkouts get separate dirs and locks, so they do not collide.
setup lock-separate-checkouts
export STUB_HANG=test
go_bg check
wait_started
unset STUB_HANG
export CABBIE_REMOTE_DIR="$T/remote/a/cabbie-wt-M1"
go check
expect_rc 0
absent "$T/remote/a/cabbie-wt-M1.lock"
exists "$D.lock"
release_bg
[ "$rc_bg" -eq 0 ] && ok || bad "first run: exit $rc_bg"
absent "$D.lock"

# A signal during the run still releases the lock.
for sig in TERM HUP; do
    setup "lock-released-on-$sig"
    export STUB_HANG=test
    go_bg check
    wait_started
    kill "-$sig" "$pid_bg"
    release_bg
    rc=$rc_bg
    cp "$T/out_bg" "$T/out"
    expect_rc 130
    lacks "==> check on alpha: ok"
    absent "$D.lock"
done

# A lock that is no longer this run's (removed by hand and retaken) is not
# removed at the end.
setup lock-not-ours-left-alone
export STUB_HANG=test
go_bg check
wait_started
echo "pid 2 on elsewhere" >"$D.lock/owner"
release_bg
rc=$rc_bg
cp "$T/out_bg" "$T/out"
expect_rc 0
has "warning: $D.lock is no longer held by this run; left in place"
[ "$(cat "$D.lock/owner")" = "pid 2 on elsewhere" ] && ok || bad "the other owner's lock was changed"
