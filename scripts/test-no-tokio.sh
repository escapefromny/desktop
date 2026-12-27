#!/bin/sh
# Proves, with the real cargo, that scripts/no-tokio.sh passes on the
# workspace as it is (snake's tokio set aside) and fails as soon as any other
# package reaches tokio: a cabbie crate's normal dependency (and so every
# cabbie crate that depends on it), a dev-dependency, a build-dependency, a
# dependency for another target (cfg(windows)) and a new crate under
# crates/; and that the dock (efny-dock), menu bar (efny-menubar) and
# settings app (efny-settings), checked for the Linux targets they ship on,
# fail when tokio reaches them on either target but not when it reaches
# them for wasm only.
#
# Usage: CARGO=/abs/path/to/cargo sh scripts/test-no-tokio.sh
# `check.sh scripts` runs it on the build host. It works on copies of the
# workspace under target/; each case adds tokio to a manifest and lets
# `cargo update --workspace --offline` record it in the copy's Cargo.lock
# (only workspace entries change; tokio is already locked for snake, so
# nothing is downloaded). Nothing builds.
set -u

: "${CARGO:?set CARGO to the absolute path of cargo}"

cd "$(dirname "$0")/.." || exit 2
root=$(pwd -P)
base=$root/target/no-tokio-selftest
W=$base/ws
export CARGO_TARGET_DIR="$base/target"
export CARGO

T=$(mktemp -d "${TMPDIR:-/tmp}/cabbie-no-tokio.XXXXXX") || exit 2
trap 'rm -rf "$T"' EXIT

pass=0
fail=0
bad() {
    fail=$((fail + 1))
    echo "FAIL: $case_name: $*"
    sed 's/^/    | /' "$T/out"
}
check_that() { if eval "$1"; then pass=$((pass + 1)); else bad "$2"; fi; }

# fresh NAME: a clean copy of the workspace in $W for case NAME.
fresh() {
    case_name=$1
    mkdir -p "$W" || exit 2
    rsync -a --no-times --checksum --delete --exclude /target/ --exclude /.git/ \
        --exclude /extension/ --exclude /docs/ "$root/" "$W/" || exit 2
}

# relock: records the edited manifests in the copy's Cargo.lock.
relock() {
    (cd "$W" && "$CARGO" update --workspace --offline) >"$T/out" 2>&1 ||
        { bad "cargo update --workspace --offline failed"; return 1; }
    grep -q '^ "tokio",$' "$W/Cargo.lock" || { bad "the edit did not reach Cargo.lock"; return 1; }
}

# guard: runs no-tokio.sh in the copy.
guard() {
    (cd "$W" && sh scripts/no-tokio.sh) >"$T/out" 2>&1
    rc=$?
}

# refused WHO: the guard failed because tokio is reached through WHO.
refused() {
    who=$1
    check_that '[ "$rc" -eq 1 ]' "exit $rc, want 1"
    check_that 'grep -qF "error: tokio is in the dependency tree" "$T/out"' "did not report tokio"
    check_that 'grep -qF "$who v" "$T/out"' "the tree does not name $who"
}

# add_dep MANIFEST SECTION: adds `tokio = "1"` under [SECTION] of
# MANIFEST, after its header if it has one, else in a new table at the end.
add_dep() {
    if grep -qxF "[$2]" "$W/$1"; then
        awk -v h="[$2]" '{ print } $0 == h { print "tokio = \"1\"" }' "$W/$1" >"$T/manifest" &&
            cp "$T/manifest" "$W/$1" || exit 2
    else
        printf '\n[%s]\ntokio = "1"\n' "$2" >>"$W/$1" || exit 2
    fi
}

# edited_case NAME MANIFEST SECTION WHO: tokio added under SECTION of
# MANIFEST fails the guard, naming WHO.
edited_case() {
    fresh "$1"
    add_dep "$2" "$3"
    rc=none
    relock && guard
    refused "$4"
}

fresh as-is
guard
check_that '[ "$rc" -eq 0 ]' "exit $rc on the unchanged workspace"
for what in \
    "every package but snake, the dock, the menu bar and settings, every target" \
    "efny-dock on x86_64-unknown-linux-gnu" \
    "efny-dock on aarch64-unknown-linux-gnu" \
    "efny-menubar on x86_64-unknown-linux-gnu" \
    "efny-menubar on aarch64-unknown-linux-gnu" \
    "efny-settings on x86_64-unknown-linux-gnu" \
    "efny-settings on aarch64-unknown-linux-gnu"; do
    check_that 'grep -qxF "ok: tokio is not in the dependency tree ($what)" "$T/out"' "no ok line for $what"
done
# gpui reaches tokio for wasm: the GPUI crates pass because only their Linux
# targets are checked, not because their trees have no tokio anywhere.
for pkg in efny-dock efny-menubar efny-settings; do
    (cd "$W" && "$CARGO" tree --locked -i tokio -p "$pkg" --target all --edges all) >"$T/out" 2>&1
    check_that 'grep -q "^tokio v" "$T/out"' "$pkg reaches no tokio even for wasm: the wasm case proves nothing"
done
# Snake's tokio is in the lock: the guard passes because it sets snake
# aside, not because tokio is missing.
check_that 'grep -q "^name = \"tokio\"$" "$W/Cargo.lock"' "tokio is not in Cargo.lock at all"

# cabbie-kvm has a [dependencies] table but no dev, build or target ones,
# and the `cabbie` binary depends on it.
edited_case normal-dependency crates/cabbie-kvm/Cargo.toml dependencies cabbie-kvm
check_that 'grep -qF "cabbie v" "$T/out"' "the dependent cabbie binary is not named"
edited_case dev-dependency crates/cabbie-kvm/Cargo.toml dev-dependencies cabbie-kvm
edited_case build-dependency crates/cabbie-kvm/Cargo.toml build-dependencies cabbie-kvm
edited_case target-dependency crates/cabbie-kvm/Cargo.toml "target.'cfg(windows)'.dependencies" cabbie-kvm

# The dock, menu bar and settings app: any Linux tokio fails, on either target alone; wasm's does not.
for pair in "dock:efny-dock" "menubar:efny-menubar" "settings:efny-settings"; do
    dir=${pair%:*}
    pkg=${pair#*:}
    manifest="crates/$dir/Cargo.toml"
    edited_case "$dir-dependency" "$manifest" dependencies "$pkg"
    edited_case "$dir-linux" "$manifest" "target.'cfg(target_os = \"linux\")'.dependencies" "$pkg"
    edited_case "$dir-x86_64" "$manifest" "target.'cfg(target_arch = \"x86_64\")'.dependencies" "$pkg"
    check_that 'grep -qF "($pkg on x86_64-unknown-linux-gnu)" "$T/out"' "not caught on x86_64"
    edited_case "$dir-aarch64" "$manifest" "target.'cfg(target_arch = \"aarch64\")'.dependencies" "$pkg"
    check_that 'grep -qF "($pkg on aarch64-unknown-linux-gnu)" "$T/out"' "not caught on aarch64"
    edited_case "$dir-dev-dependency" "$manifest" dev-dependencies "$pkg"

    fresh "$dir-wasm-only"
    add_dep "$manifest" "target.'cfg(target_family = \"wasm\")'.dependencies"
    rc=none
    relock && guard
    check_that '[ "$rc" -eq 0 ]' "exit $rc: a wasm-only tokio must not fail $pkg"
    check_that 'grep -qxF "ok: tokio is not in the dependency tree ($pkg on aarch64-unknown-linux-gnu)" "$T/out"' "no ok line"
done

fresh new-crate
mkdir -p "$W/crates/newcrate/src" || exit 2
printf '[package]\nname = "newcrate"\nversion = "0.1.0"\nedition = "2024"\n\n[dependencies]\ntokio = "1"\n' \
    >"$W/crates/newcrate/Cargo.toml"
: >"$W/crates/newcrate/src/lib.rs"
rc=none
relock && guard
refused newcrate

case_name=summary
echo "test-no-tokio: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
