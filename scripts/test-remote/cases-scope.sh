# check.sh covers cabbie's packages and leaves snake (crates/snake, package
# escapefromny) to its own gate. Sourced by scripts/test-remote.sh after
# lib.sh and cases-check.sh (for `stage`).

# crate DIR TEXT: writes crates/DIR/Cargo.toml in the fake workspace.
crate() {
    mkdir -p "$W/crates/$1" && printf '%b' "$2" >"$W/crates/$1/Cargo.toml" || exit 2
}

# Every crate under crates/ but snake, by its [package] name (not its
# directory, a [lib] or a [[bin]] name), in directory order.
setup scope-every-cabbie-crate
crate cabbie-b '[package]\nname = "cabbie-b"\n'
crate kvm '[lib]\nname = "not_this"\n\n[package]\nname = "cabbie-kvm-real"\n\n[[bin]]\nname = "nor-this"\n'
stage fmt
expect_rc 0
[ "$(cat "$T/calls")" = "cargo fmt --check -p cabbie-a -p cabbie-b -p cabbie-kvm-real" ] && ok ||
    bad "fmt calls: $(cat "$T/calls")"
has "==> cargo fmt --check -p cabbie-a -p cabbie-b -p cabbie-kvm-real"

# Spacing around `=` is allowed; a name in another table is not taken.
setup scope-name-spacing
crate cabbie-a '[package]\nname="cabbie-a"\n'
crate other '[package]\ndescription = "x"\nname   =   "spaced"\n\n[dependencies]\nname = "dep"\n'
stage fmt
expect_rc 0
[ "$(cat "$T/calls")" = "cargo fmt --check -p cabbie-a -p spaced" ] && ok || bad "fmt calls: $(cat "$T/calls")"

# snake is left out by its directory, whatever its package is called.
setup scope-snake-renamed
crate snake '[package]\nname = "snake-renamed"\n'
stage fmt
expect_rc 0
[ "$(cat "$T/calls")" = "cargo fmt --check -p cabbie-a" ] && ok || bad "fmt calls: $(cat "$T/calls")"

# No cabbie crate at all is an error, never an fmt of nothing (which would
# be `cargo fmt --check`: the whole workspace, snake included).
setup scope-only-snake
rm -r "$W/crates/cabbie-a"
stage fmt
[ "$rc" -ne 0 ] && ok || bad "exit 0 with no cabbie crate"
has "error: no cabbie package under crates/"
[ ! -s "$T/calls" ] && ok || bad "cargo ran: $(cat "$T/calls")"

setup scope-no-crates-dir
rm -r "$W/crates"
stage fmt
[ "$rc" -ne 0 ] && ok || bad "exit 0 with no crates/"
has "error: no cabbie package under crates/"
[ ! -s "$T/calls" ] && ok || bad "cargo ran: $(cat "$T/calls")"

# A manifest with no [package] name stops the gate before cargo runs.
setup scope-no-package-name
crate broken '[workspace]\nmembers = []\n'
stage fmt
[ "$rc" -ne 0 ] && ok || bad "exit 0 with a nameless manifest"
has "error: no package name in crates/broken/Cargo.toml"
[ ! -s "$T/calls" ] && ok || bad "cargo ran: $(cat "$T/calls")"

# The default run stops at fmt on that error: nothing else runs.
setup scope-error-stops-the-gate
crate broken '[package]\n'
stage
[ "$rc" -ne 0 ] && ok || bad "exit 0 with a nameless manifest"
[ ! -s "$T/calls" ] && ok || bad "cargo ran: $(cat "$T/calls")"
lacks "fake script tests ok"

# clippy, test and the no-tokio guard exclude snake's package by name.
setup scope-cargo-excludes-snake && stage clippy test no-tokio
expect_rc 0
grep -v -- '-p cabbie-devices' "$T/calls" >"$T/wide"
[ "$(wc -l <"$T/wide")" -eq 3 ] && ok || bad "want 3 workspace calls: $(tr '\n' '|' <"$T/wide")"
while read -r line; do
    case "$line " in
        *" --workspace --exclude escapefromny "*) ok ;;
        *) bad "snake not excluded: $line" ;;
    esac
done <"$T/wide"
