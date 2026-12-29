# `remote.sh check`, check.sh stages, validation and build-host selection.
# Sourced by scripts/test-remote.sh after lib.sh.

# --- check over ssh ----------------------------------------------------------
setup check-ok && go check
expect_rc 0
has "==> check on alpha: ok"
has "fake test ok"
has "ok: tokio is not in the dependency tree"
has "fake script tests ok"
has "fake device-target tests ok"
has "fake parity-tool tests ok"
has "fake locked tests ok"
has "fake no-tokio tests ok"
called "ssh alpha"
called "rsync alpha:$D/"
called "cargo clippy --locked --workspace --exclude escapefromny --all-targets -- -D warnings"
called "cargo clippy --locked -p cabbie-devices --test device -- -D warnings"
called "cargo test --locked --workspace --exclude escapefromny"
not_called "cargo test --locked -p cabbie-devices --test device"
exists "$D/scripts/check.sh"
exists "$D/README.md"

# Every cargo call but fmt (which resolves nothing) passes --locked, so a
# Cargo.lock that is stale as committed fails the gate instead of being
# rewritten in the remote copy.
setup check-every-call-locked && go check
expect_rc 0
grep '^cargo ' "$T/calls" | grep -v '^cargo fmt ' >"$T/resolving"
[ "$(wc -l <"$T/resolving")" -eq 4 ] && ok || bad "want 4 resolving calls: $(tr '\n' '|' <"$T/resolving")"
while read -r line; do
    all=${line#cargo }
    case " ${all%% -- *} " in
        *" --locked "*) ok ;;
        *) bad "without --locked: $line" ;;
    esac
done <"$T/resolving"

# The fake cargo itself refuses an unlocked call, so a new stage without
# --locked fails every case above; --locked after `--` goes to the test
# binary and does not count.
setup fake-cargo-refuses-unlocked
for args in "test --workspace" "clippy --workspace -- --locked" "tree -i tokio"; do
    PATH="$T/bin:$PATH" cargo $args >"$T/out" 2>&1
    rc=$?
    expect_rc 96
    has "without --locked would rewrite a stale Cargo.lock"
done

for sub in fmt clippy test; do
    setup "check-$sub-fails" && export STUB_FAIL=$sub && go check
    expect_rc 1
    has "fake $sub failure"
    has "==> check on alpha: FAILED: check"
done
lacks "ok: tokio is not in the dependency tree"

setup check-host-down && export STUB_DOWN=1 && go check
expect_rc 1
has "Connection refused"
has "==> check on alpha: FAILED: lock"
lacks "warning:"
not_called "rsync"

setup check-rsync-fails && export STUB_RSYNC_FAIL=1 && go check
expect_rc 1
has "==> check on alpha: FAILED: rsync"
not_called "cargo"

setup check-refuses-foreign-dir
mkdir -p "$D" && echo keep >"$D/precious"
go check
expect_rc 1
has "refusing to rsync --delete into $D"
has "FAILED: prepare"
exists "$D/precious"
not_called "rsync"

setup check-refuses-file-as-dir
mkdir -p "$(dirname "$D")" && echo x >"$D"
go check
expect_rc 1
has "exists and is not a directory"
not_called "rsync"

setup check-empty-dir-ok
mkdir -p "$D"
go check
expect_rc 0

setup check-delete-and-excludes
mkdir -p "$D/scripts" "$W/target" "$W/.git"
echo old >"$D/stale" && echo x >"$D/scripts/check.sh"
echo x >"$W/target/big" && echo x >"$W/.git/HEAD"
go check
expect_rc 0
absent "$D/stale"
absent "$D/target"
absent "$D/.git"
exists "$D/README.md"

# --- check.sh stages ---------------------------------------------------------
stage() {
    (cd "$W" && PATH="$T/bin:$PATH" CARGO="$T/bin/cargo" sh scripts/check.sh "$@") >"$T/out" 2>&1
    rc=$?
}
setup stages-default && stage
expect_rc 0
want="cargo fmt --check -p cabbie-a
cargo clippy --locked --workspace --exclude escapefromny --all-targets -- -D warnings
cargo clippy --locked -p cabbie-devices --test device -- -D warnings
cargo test --locked --workspace --exclude escapefromny
cargo tree --locked -i tokio --workspace --exclude escapefromny --target all --all-features --edges all"
[ "$(cat "$T/calls")" = "$want" ] && ok || bad "stage order: $(tr '\n' '|' <"$T/calls")"
has "fake script tests ok"
has "fake device-target tests ok"
has "fake parity-tool tests ok"
has "fake locked tests ok"
has "fake no-tokio tests ok"

setup stages-test-only && stage test
expect_rc 0
[ "$(cat "$T/calls")" = "cargo test --locked --workspace --exclude escapefromny" ] && ok || bad "calls: $(cat "$T/calls")"
lacks "fake script tests ok"
lacks "fake parity-tool tests ok"

setup stages-unknown && stage fmt lint
expect_rc 2
has "error: unknown stage 'lint'"
[ ! -s "$T/calls" ] && ok || bad "ran a stage before rejecting"

setup stages-no-cargo
(cd "$W" && env -u CARGO sh scripts/check.sh test) >"$T/out" 2>&1
rc=$?
[ "$rc" -ne 0 ] && ok || bad "exit 0 without CARGO"
has "set CARGO to the absolute path of cargo"

# --- validation: exit 2 before contacting the host ---------------------------
check_invalid() {
    expect_rc 2
    has "error: "
    [ ! -s "$T/calls" ] && ok || bad "host was contacted"
}
setup no-args && go && check_invalid
setup bad-mode && go deploy && check_invalid
setup old-mode-gate && go gate && check_invalid
setup two-args && go check check && check_invalid
for h in "" "-oProxyCommand=x" "alpha;id" "alpha beta" 'a$(id)'; do
    setup "host:$h" && export CABBIE_REMOTE_HOST="$h" && go check && check_invalid
done
for d in work/cabbie "/home/tester/my work/cabbie" "/home/tester/it's/cabbie" \
    '/home/tester/$(id)/cabbie' /home/tester/build/../cabbie /home/tester/./build/cabbie \
    /home//tester/cabbie /home/tester/build/cabbie/ /home/tester / "" \
    /home/tester/work /home/tester/work/cabbie /home/tester/work/escapefromny/cabbie; do
    setup "dir:$d" && export CABBIE_REMOTE_DIR="$d" && go device-tests && check_invalid
done
has "must not be under /home/tester/work"

# Only the Syncthing folder itself is refused, not a sibling sharing its prefix.
setup dir-sibling-of-synced
export CABBIE_REMOTE_DIR=/home/tester/workshop/x/cabbie STUB_DOWN=1
go check
expect_rc 1
called "ssh alpha"

# --- default remote dir: one per checkout ------------------------------------
setup defaults
unset CABBIE_REMOTE_HOST CABBIE_REMOTE_DIR
export STUB_DOWN=1
go check
called "ssh buildserver"
has "==> lock buildserver:/home/tester/build/escapefromny/cabbie.lock"

setup default-user
unset CABBIE_REMOTE_DIR CABBIE_REMOTE_USER
export STUB_DOWN=1
go check
has "==> lock alpha:/home/$(id -un)/build/escapefromny/cabbie.lock"

# The refusal of ~/work follows the user.
setup other-user-work
export CABBIE_REMOTE_USER=someone CABBIE_REMOTE_DIR=/home/someone/work/cabbie
go check
expect_rc 2
has "must not be under /home/someone/work"

for u in "" -x .. a/b 'a b'; do
    setup "bad-user-[$u]"
    export CABBIE_REMOTE_USER="$u"
    go check
    expect_rc 2
    has "invalid CABBIE_REMOTE_USER"
done

setup default-dir-worktree cabbie-wt-M1
unset CABBIE_REMOTE_DIR
export STUB_DOWN=1
go check
has "==> lock alpha:/home/tester/build/escapefromny/cabbie-wt-M1.lock"

setup default-dir-bad-checkout-name "my cabbie"
unset CABBIE_REMOTE_DIR
go check
check_invalid
has "derived from the checkout directory name; set CABBIE_REMOTE_DIR"

# --- on the build host: no ssh, local rsync or in place ----------------------
setup build-host-local-rsync && export STUB_HOSTNAME=alpha.lan && go check
expect_rc 0
has "==> check on alpha: ok"
not_called "ssh"
grep -qxF "rsync $D/" "$T/calls" && ok || bad "no local rsync to $D/: $(cat "$T/calls")"
exists "$D/README.md"
called "cargo test --locked --workspace"
absent "$D.lock"

setup build-host-in-place && export STUB_HOSTNAME=alpha CABBIE_REMOTE_DIR="$W" && go check
expect_rc 0
has "==> running in place in $W"
not_called "ssh"
not_called "rsync"
called "cargo test --locked --workspace"
absent "$W.lock"

setup build-host-in-place-device && export STUB_HOSTNAME=alpha CABBIE_REMOTE_DIR="$W" && echo rule >"$T/rule"
go device-tests
expect_rc 0
has "==> running in place in $W"
has "device tests: ok; 2 ran"
not_called "ssh"
not_called "rsync"

setup other-host-not-local && export STUB_HOSTNAME=alphabet && go check
expect_rc 0
called "ssh alpha"

setup hostname-fails-means-remote && export STUB_HOSTNAME=FAIL && go check
expect_rc 0
called "ssh alpha"
