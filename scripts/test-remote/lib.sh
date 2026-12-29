# Stubs and helpers for scripts/test-remote.sh. Sourced, not run.
#
# Stub `ssh`, `rsync`, `hostname`, `sh` and `cargo` go first on PATH:
#
#   ssh       runs the "remote" command locally through `sh -c`.
#   sh        for `sh -c CMD` (ssh, and remote.sh on the build host),
#             replaces the build host's cargo with the fake one and the udev
#             rule with $T/rule; anything else goes to /bin/sh unchanged.
#   rsync     drops any "host:" prefix and syncs locally.
#   hostname  prints $STUB_HOSTNAME (default testbox), or fails if it is
#             FAIL.
#   cargo     a fake whose behavior is set through STUB_* variables. It
#             fails any call that resolves dependencies (everything but
#             fmt) without --locked: real cargo would quietly rewrite a
#             stale Cargo.lock there instead of failing the gate. It logs
#             the EFNY_CONFIGS_DIR it runs with to $T/envs.
#
# Every stub call is logged to $T/calls.

T=$(mktemp -d "${TMPDIR:-/tmp}/cabbie-test-remote.XXXXXX") || exit 2
trap 'rm -rf "$T"' EXIT
T=$(cd "$T" && pwd -P)
mkdir -p "$T/bin"
export T

cat >"$T/bin/ssh" <<'EOF'
#!/bin/sh
[ $# -eq 5 ] && [ "$1" = -o ] && [ "$2" = BatchMode=yes ] && [ "$3" = -- ] || { echo "ssh stub: bad args: $*" >&2; exit 99; }
echo "ssh $4" >>"$T/calls"
[ -z "${STUB_DOWN-}" ] || { echo "ssh: connect to host $4: Connection refused" >&2; exit 255; }
case $5 in
    *71-cabbie-test-ignore.rules*) [ -z "${STUB_PROBE-}" ] || { echo "$STUB_PROBE"; exit 0; } ;;
esac
exec sh -c "$5"
EOF

cat >"$T/bin/sh" <<'EOF'
#!/bin/sh
if [ $# -eq 2 ] && [ "$1" = -c ]; then
    cmd=$(printf '%s' "$2" | sed -e "s#/home/tester/.cargo/bin/cargo#$T/bin/cargo#g" \
        -e "s#/etc/udev/rules.d/71-cabbie-test-ignore.rules#$T/rule#g")
    exec /bin/sh -c "$cmd"
fi
exec /bin/sh "$@"
EOF

cat >"$T/bin/rsync" <<'EOF'
#!/bin/sh
eval "dest=\${$#}"
echo "rsync $dest" >>"$T/calls"
echo "rsync-args: $*" >>"$T/calls"
[ -z "${STUB_RSYNC_FAIL-}" ] || { echo "rsync: connection unexpectedly closed" >&2; exit 12; }
n=$#
for a in "$@"; do
    n=$((n - 1))
    if [ "$n" -eq 0 ]; then set -- "$@" "${dest#*:}"; else set -- "$@" "$a"; fi
    shift
done
exec /usr/bin/rsync "$@"
EOF

cat >"$T/bin/hostname" <<'EOF'
#!/bin/sh
[ "${STUB_HOSTNAME-testbox}" != FAIL ] || exit 1
echo "${STUB_HOSTNAME-testbox}"
EOF

cat >"$T/bin/cargo" <<'EOF'
#!/bin/sh
echo "cargo $*" >>"$T/calls"
echo "EFNY_CONFIGS_DIR=${EFNY_CONFIGS_DIR-unset}" >>"$T/envs"
case $1 in
    fmt | clippy | test | tree) ;;
    *) echo "fake cargo: unexpected $*" >&2; exit 98 ;;
esac
# cargo's own arguments: everything before a lone `--`.
all="$*"
own=" ${all%% -- *} "
case "$1:$own" in
    fmt:*) ;;
    *" --locked "*) ;;
    *) echo "fake cargo: $1 without --locked would rewrite a stale Cargo.lock" >&2; exit 96 ;;
esac
[ "$1" != tree ] || { echo "error: package ID specification \`tokio\` did not match any packages" >&2; exit 101; }
if [ "${STUB_HANG-}" = "$1" ]; then
    : >"$T/started"
    timeout 60 cat "$T/fifo" >/dev/null
fi
summary() { printf '\ntest result: %s. %s passed; %s failed; %s ignored; 0 measured; %s filtered out; finished in 0.00s\n' "$@"; }
if [ "$*" = "test --locked -p cabbie-devices --test device -- --include-ignored" ]; then
    [ "${CABBIE_DEVICE_TESTS-}" = 1 ] || { echo "fake cargo: CABBIE_DEVICE_TESTS not set" >&2; exit 97; }
    case ${STUB_DEVICE-two} in
        zero) echo 'running 0 tests'; summary ok 0 0 0 0 ;;
        two) printf 'running 2 tests\ntest a ... ok\ntest b ... ok\n'; summary ok 2 0 0 0 ;;
        guardskip)
            printf 'running 1 test\nSKIPPED device test a: /etc/udev/rules.d/71-cabbie-test-ignore.rules does not exist\ntest a ... ok\n'
            summary ok 1 0 0 0
            ;;
        ignored) printf 'running 2 tests\ntest a ... ok\ntest b ... ignored\n'; summary ok 1 0 1 0 ;;
        filtered) printf 'running 1 test\ntest a ... ok\n'; summary ok 1 0 0 1 ;;
        fail) printf 'running 2 tests\ntest a ... ok\ntest b ... FAILED\n'; summary FAILED 1 1 0 0; exit 101 ;;
        nobuild) echo "error: could not compile \`cabbie-devices\`" >&2; exit 101 ;;
    esac
    exit 0
fi
[ "${STUB_FAIL-}" != "$1" ] || { echo "fake $1 failure"; exit 1; }
echo "fake $1 ok"
EOF
chmod +x "$T/bin/ssh" "$T/bin/sh" "$T/bin/rsync" "$T/bin/hostname" "$T/bin/cargo"

pass=0
fail=0
ok() { pass=$((pass + 1)); }
bad() {
    fail=$((fail + 1))
    echo "FAIL: $case_name: $*"
    sed 's/^/    | /' "$T/out"
}

# setup NAME [CHECKOUT]: fresh fake workspace in $T/src/CHECKOUT (default
# cabbie), the configs repo beside it ($T/src/configs, with keys/), and an
# empty remote, default stub behavior. $W is the workspace, $D the remote
# dir; EFNY_CONFIGS_DIR is unset.
setup() {
    case_name=$1
    W=$T/src/${2-cabbie}
    rm -rf "$T/src" "$T/remote" "$T/rule" "$T/started" "$T/fifo"
    mkdir -p "$W/scripts" "$T/remote"
    for s in remote.sh check.sh device-tests.sh no-tokio.sh; do
        cp "$root/scripts/$s" "$W/scripts/" || exit 2
    done
    # check.sh runs the self-tests; the copy must not recurse into them.
    echo 'echo "fake script tests ok"' >"$W/scripts/test-remote.sh"
    echo 'echo "fake device-target tests ok"' >"$W/scripts/test-device-target.sh"
    echo 'echo "fake parity-tool tests ok"' >"$W/scripts/test-parity-tool.sh"
    echo 'echo "fake locked tests ok"' >"$W/scripts/test-locked.sh"
    echo 'echo "fake no-tokio tests ok"' >"$W/scripts/test-no-tokio.sh"
    echo marker >"$W/README.md"
    # One cabbie crate and snake: check.sh's fmt names cabbie's packages.
    mkdir -p "$W/crates/cabbie-a" "$W/crates/snake"
    printf '[package]\nname = "cabbie-a"\n' >"$W/crates/cabbie-a/Cargo.toml"
    printf '[package]\nname = "escapefromny"\n\n[[bin]]\nname = "snake"\n' >"$W/crates/snake/Cargo.toml"
    mkdir -p "$T/src/configs/keys" && echo 'format = 1' >"$T/src/configs/keys/settings.toml"
    : >"$T/calls"
    : >"$T/envs"
    : >"$T/out"
    unset STUB_DOWN STUB_PROBE STUB_RSYNC_FAIL STUB_FAIL STUB_DEVICE STUB_HANG STUB_HOSTNAME EFNY_CONFIGS_DIR
    export CABBIE_REMOTE_HOST=alpha CABBIE_REMOTE_USER=tester CABBIE_REMOTE_DIR="$T/remote/a/cabbie"
    D=$CABBIE_REMOTE_DIR
}
go() {
    PATH="$T/bin:$PATH" sh "$W/scripts/remote.sh" "$@" >"$T/out" 2>&1
    rc=$?
}

# go_bg ARGS: starts remote.sh in the background, output in $T/out_bg.
# With STUB_HANG=<cargo subcommand> the fake cargo touches $T/started and
# blocks on $T/fifo until release_bg.
go_bg() {
    mkfifo "$T/fifo"
    PATH="$T/bin:$PATH" sh "$W/scripts/remote.sh" "$@" >"$T/out_bg" 2>&1 &
    pid_bg=$!
}
# wait_started: waits (bounded, 10 s) for the hung fake cargo.
wait_started() {
    i=0
    while [ ! -e "$T/started" ] && [ "$i" -lt 200 ]; do
        sleep 0.05
        i=$((i + 1))
    done
    [ -e "$T/started" ] && ok || bad "background run never reached cargo"
}
# release_bg: unblocks the hung fake cargo (or kills the run if it never
# got there) and collects its exit status in $rc_bg.
release_bg() {
    if [ -e "$T/started" ]; then
        timeout 10 sh -c 'echo go >"$1"' _ "$T/fifo"
    else
        kill "$pid_bg" 2>/dev/null
    fi
    wait "$pid_bg"
    rc_bg=$?
}

expect_rc() { [ "$rc" -eq "$1" ] && ok || bad "exit $rc, want $1"; }
has() { grep -qF -- "$1" "$T/out" && ok || bad "missing: $1"; }
lacks() { grep -qF -- "$1" "$T/out" && bad "unexpected: $1" || ok; }
called() { grep -qF -- "$1" "$T/calls" && ok || bad "no call: $1"; }
not_called() { grep -qF -- "$1" "$T/calls" && bad "unexpected call: $1" || ok; }
# configs_env DIR: every cargo call ran with EFNY_CONFIGS_DIR=DIR.
configs_env() {
    [ -s "$T/envs" ] && [ "$(grep -cvxF "EFNY_CONFIGS_DIR=$1" "$T/envs")" -eq 0 ] && ok ||
        bad "want EFNY_CONFIGS_DIR=$1 for every cargo call: $(sort -u "$T/envs" | tr '\n' '|')"
}
calls_count() { [ "$(grep -cF -- "$1" "$T/calls")" -eq "$2" ] && ok || bad "want $2 calls of: $1"; }
exists() { [ -e "$1" ] && ok || bad "missing file: $1"; }
absent() { [ ! -e "$1" ] && ok || bad "should not exist: $1"; }
