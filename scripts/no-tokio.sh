#!/bin/sh
# Fails if tokio appears anywhere in the dependency tree of any workspace
# package but snake (crates/snake, package escapefromny), which keeps tokio
# by decision, and the GPUI processes (crates/dock, package efny-dock;
# crates/menubar, package efny-menubar; crates/settings, package
# efny-settings) and what they share (crates/efnyui). A cabbie crate or any new crate that reaches tokio,
# directly or through another package, fails it.
# scripts/test-no-tokio.sh proves it.
#
# The dock, menu bar and settings app are checked for the targets they ship
# on (x86_64 and aarch64 Linux) with the features they ship with: gpui
# reaches tokio through wasm-bindgen-futures for wasm only, which no Linux
# build links.
#
# Usage: CARGO=/abs/path/to/cargo sh scripts/no-tokio.sh
# Covers every target platform, every feature and every edge kind (normal,
# build, dev), so a target-specific, feature-gated or build-only tokio is
# caught too. --locked: the tree is the committed Cargo.lock's, and a stale
# lock is an error. scripts/check.sh runs it on the build host.
#
# `cargo tree -i tokio` exits 0 and prints the inverted tree (its root a
# `tokio v` line) when tokio is in the selected packages' tree. When it is
# not, it exits non-zero with "did not match any packages" (snake's tokio in
# Cargo.lock does not count), or, with one --target where tokio is locked
# for others, exits 0 with "nothing to print". Any other output is an
# error, never a pass.
set -u

: "${CARGO:?set CARGO to the absolute path of cargo}"

cd "$(dirname "$0")/.."

# check WHAT ARGS...: `cargo tree -i tokio ARGS` must not match.
check() {
    what=$1
    shift
    out=$("$CARGO" tree --locked -i tokio "$@" 2>&1)
    rc=$?
    if printf '%s\n' "$out" | grep -q '^tokio v'; then
        echo "error: tokio is in the dependency tree ($what):" >&2
        echo "$out" >&2
        exit 1
    fi
    case "$rc:$out" in
        [1-9]*"did not match any packages"* | 0:*"nothing to print"*)
            echo "ok: tokio is not in the dependency tree ($what)"
            ;;
        *)
            echo "error: cargo tree failed ($what):" >&2
            echo "$out" >&2
            exit 1
            ;;
    esac
}

check "every package but snake, the dock, the menu bar and settings, every target" \
    --workspace --exclude escapefromny --exclude efny-dock --exclude efny-menubar --exclude efny-settings --exclude efnyui \
    --target all --all-features --edges all
for pkg in efny-dock efny-menubar efny-settings efnyui; do
    for target in x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu; do
        check "$pkg on $target" -p "$pkg" --target "$target" --edges all
    done
done
