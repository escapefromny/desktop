#!/bin/sh
# Runs cabbie's gate on the build host: fmt, clippy, tests, the no-Tokio
# guard and the script self-tests.
#
# The workspace also holds snake (crates/snake, package escapefromny),
# which keeps tokio and has its own gate, so every stage covers every
# package but snake: fmt the packages under crates/ other than
# crates/snake, clippy and test with --workspace --exclude escapefromny.
#
# Usage: CARGO=/abs/path/to/cargo sh scripts/check.sh [stage...]
#
# Stages, all of them in this order by default:
#   fmt       cargo fmt --check -p <each of cabbie's packages>
#   clippy    clippy -D warnings over every target, including the `device`
#             test target, which --all-targets skips because it is
#             `test = false`
#   test      cargo test --locked --workspace --exclude escapefromny (never
#             builds or runs device tests)
#   no-tokio  scripts/no-tokio.sh
#   scripts   scripts/test-remote.sh, scripts/test-device-target.sh,
#             scripts/test-locked.sh, scripts/test-no-tokio.sh and
#             scripts/test-parity-tool.sh
#
# Every cargo call that resolves dependencies passes --locked (fmt resolves
# nothing): a Cargo.lock that is stale as committed fails the gate, where
# cargo would otherwise rewrite it in the build copy and pass.
#
# `just check` runs this on buildserver through scripts/remote.sh, from a
# copy outside the Syncthing folder. Run it directly only there.
set -eu

: "${CARGO:?set CARGO to the absolute path of cargo}"

cd "$(dirname "$0")/.."

# snake's package and directory: outside cabbie's gate.
SNAKE_PKG=escapefromny
SNAKE_DIR=crates/snake

# Prints cabbie's packages, one `-p NAME` pair per line: the [package] name
# of every crates/*/Cargo.toml but snake's. Fails if there is none.
cabbie_packages() {
    found=0
    for manifest in crates/*/Cargo.toml; do
        [ -f "$manifest" ] || continue
        [ "${manifest%/Cargo.toml}" != "$SNAKE_DIR" ] || continue
        name=$(awk '
            /^\[/ { in_package = ($0 == "[package]") }
            in_package && /^name *= *"[^"]*" *$/ { sub(/^name *= *"/, ""); sub(/" *$/, ""); print; exit }
        ' "$manifest")
        [ -n "$name" ] || { echo "error: no package name in $manifest" >&2; return 1; }
        echo "-p $name"
        found=1
    done
    [ "$found" = 1 ] || { echo "error: no cabbie package under crates/" >&2; return 1; }
}

stages="fmt clippy test no-tokio scripts"
[ $# -gt 0 ] || set -- $stages
for stage; do
    case " $stages " in
        *" $stage "*) ;;
        *)
            echo "error: unknown stage '$stage' (stages: $stages)" >&2
            exit 2
            ;;
    esac
done

for stage; do
    case $stage in
        fmt)
            packages=$(cabbie_packages)
            echo "==> cargo fmt --check" $packages
            "$CARGO" fmt --check $packages
            ;;
        clippy)
            echo "==> cargo clippy --locked --workspace --exclude $SNAKE_PKG --all-targets -- -D warnings"
            "$CARGO" clippy --locked --workspace --exclude "$SNAKE_PKG" --all-targets -- -D warnings
            echo "==> cargo clippy --locked -p cabbie-devices --test device -- -D warnings"
            "$CARGO" clippy --locked -p cabbie-devices --test device -- -D warnings
            ;;
        test)
            echo "==> cargo test --locked --workspace --exclude $SNAKE_PKG"
            "$CARGO" test --locked --workspace --exclude "$SNAKE_PKG"
            ;;
        no-tokio)
            echo "==> no-tokio guard"
            sh scripts/no-tokio.sh
            ;;
        scripts)
            echo "==> scripts/test-remote.sh"
            sh scripts/test-remote.sh
            echo "==> scripts/test-device-target.sh"
            sh scripts/test-device-target.sh
            echo "==> scripts/test-locked.sh"
            sh scripts/test-locked.sh
            echo "==> scripts/test-no-tokio.sh"
            sh scripts/test-no-tokio.sh
            echo "==> scripts/test-parity-tool.sh"
            sh scripts/test-parity-tool.sh
            ;;
    esac
done
