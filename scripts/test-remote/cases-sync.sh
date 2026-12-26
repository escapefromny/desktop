# What remote.sh syncs, and where to. Sourced by scripts/test-remote.sh
# after lib.sh.

# --- the remote dir resolves to itself ---------------------------------------
# The /home/tester/work refusal is textual, so a symlink on the way could
# lead into the Syncthing folder. A remote dir that resolves anywhere else
# is refused before the lock, the mkdir or rsync writes anything.
symlink_refused() {
    expect_rc 1
    has "resolves to $1"
    has "FAILED: remote dir"
    not_called "rsync"
    not_called "cargo"
    absent "$T/remote/real/cabbie"
    absent "$T/remote/real/cabbie.lock"
}
for mode in check device-tests; do
    setup "dir-through-symlink-$mode" && echo rule >"$T/rule"
    mkdir -p "$T/remote/real" && ln -s real "$T/remote/link"
    export CABBIE_REMOTE_DIR="$T/remote/link/cabbie"
    go "$mode"
    symlink_refused "$T/remote/real"
done

setup dir-is-a-symlink
mkdir -p "$T/remote/real/cabbie/scripts" && echo x >"$T/remote/real/cabbie/scripts/check.sh"
ln -s real/cabbie "$T/remote/alias"
export CABBIE_REMOTE_DIR="$T/remote/alias"
go check
expect_rc 1
has "resolves to $T/remote/real/cabbie"
not_called "rsync"
absent "$T/remote/alias.lock"

setup dir-is-a-dangling-symlink
ln -s nowhere "$T/remote/dangling"
export CABBIE_REMOTE_DIR="$T/remote/dangling/cabbie"
go check
expect_rc 1
has "FAILED: remote dir"
not_called "rsync"
absent "$T/remote/nowhere"

# A real path, existing or not, still works.
setup dir-real-and-new && export CABBIE_REMOTE_DIR="$T/remote/new/deeper/cabbie"
go check
expect_rc 0
exists "$T/remote/new/deeper/cabbie/README.md"

# --- the remote build cache survives --delete --------------------------------
setup target-survives-delete && go check
mkdir -p "$D/target/debug" && echo cache >"$D/target/debug/keep"
echo stale >"$D/stale"
go check
expect_rc 0
exists "$D/target/debug/keep"
absent "$D/stale"

# --- rsync never prompts -----------------------------------------------------
setup rsync-batch-mode && go check
expect_rc 0
called "rsync-args: -e ssh -o BatchMode=yes "

# On the build host rsync is local: no ssh, so no -e.
setup rsync-local-on-build-host && export STUB_HOSTNAME=alpha && go check
expect_rc 0
called "rsync $D/"
not_called "rsync-args: -e"
not_called "ssh"

# --- a changed file is newer than the remote build ---------------------------
# rsync -a would copy a changed file with its own, older mtime (a restored
# file, a cherry-pick, a shared remote dir), and cargo, comparing mtimes,
# would test the previous build. Changed files must land newer than any
# build output; unchanged ones are left alone, so nothing is rebuilt for
# nothing.
setup stale-mtime && go check
mkdir -p "$D/target" && touch -t 200101010000 "$D/target/build-stamp"
echo "a change" >"$W/README.md" && touch -t 200001010000 "$W/README.md"
go check
expect_rc 0
[ "$(cat "$D/README.md")" = "a change" ] && ok || bad "README.md not synced"
[ "$D/README.md" -nt "$D/target/build-stamp" ] && ok ||
    bad "a changed file landed older than the build: $(ls -l "$D/README.md" "$D/target/build-stamp")"

# Same size, same mtime, other content (a file restored over the copy).
setup stale-same-size-and-mtime
echo "aaaa" >"$W/README.md" && touch -t 200001010000 "$W/README.md"
go check
touch -t 200001010000 "$D/README.md"
mkdir -p "$D/target" && touch -t 200101010000 "$D/target/build-stamp"
echo "bbbb" >"$W/README.md" && touch -t 200001010000 "$W/README.md"
go check
expect_rc 0
[ "$(cat "$D/README.md")" = "bbbb" ] && ok || bad "same-size change not synced: $(cat "$D/README.md")"
[ "$D/README.md" -nt "$D/target/build-stamp" ] && ok || bad "same-size change landed older than the build"

setup unchanged-files-keep-their-mtime && go check
touch -t 200001010000 "$D/scripts/check.sh"
go check
expect_rc 0
touch -t 200001020000 "$T/ref"
[ "$D/scripts/check.sh" -ot "$T/ref" ] && ok || bad "an unchanged file was touched: $(ls -l "$D/scripts/check.sh")"

# --- only what cabbie's gate needs is synced ---------------------------------
setup sync-skips-bulk
for f in extension/node_modules/m/index.js extension/src/a.ts docs/loops/l/r.md \
    docs/plans/p.md docs/reviews/r.md docs/specs/s.md docs/history/x.commit-map \
    crates/cabbie-a/node_modules/m.js target/debug/x docs/cabbie-test.md docs/acceptance/a.md \
    crates/snake/src/main.rs tools/t/README.md install/i.sh defaults/settings.toml todo.md; do
    case $f in */*) mkdir -p "$W/${f%/*}" || exit 2 ;; esac
    echo "$f" >"$W/$f" || exit 2
done
go check
expect_rc 0
for f in docs/cabbie-test.md docs/acceptance/a.md crates/snake/src/main.rs crates/snake/Cargo.toml \
    crates/cabbie-a/Cargo.toml tools/t/README.md install/i.sh defaults/settings.toml todo.md \
    scripts/check.sh README.md; do
    exists "$D/$f"
done
for f in extension docs/loops docs/plans docs/reviews docs/specs docs/history \
    crates/cabbie-a/node_modules target; do
    absent "$D/$f"
done

# --- the configs repo goes with the workspace ----------------------------------
# The tests read cabbie's keys tree from the configs repo (EFNY_CONFIGS_DIR,
# else configs beside the workspace); the build host gets a copy in
# .efny-configs/ of the remote dir and runs the checks with the variable
# pointing at it.
setup configs-synced
mkdir -p "$T/src/configs/.git" && echo x >"$T/src/configs/.git/HEAD"
echo "# keys" >"$T/src/configs/keys/FORMAT.md"
go check
expect_rc 0
called "rsync alpha:$D/.efny-configs/"
exists "$D/.efny-configs/keys/settings.toml"
exists "$D/.efny-configs/keys/FORMAT.md"
absent "$D/.efny-configs/.git"
configs_env "$D/.efny-configs"
has "==> rsync $T/src/configs to alpha:$D/.efny-configs/"

# The copy is exact (--delete), and the workspace's --delete leaves it be.
setup configs-copy-is-exact && go check
echo stale >"$D/.efny-configs/keys/stale.toml"
rm "$T/src/configs/keys/settings.toml" && echo new >"$T/src/configs/keys/new.toml"
go check
expect_rc 0
absent "$D/.efny-configs/keys/stale.toml"
absent "$D/.efny-configs/keys/settings.toml"
exists "$D/.efny-configs/keys/new.toml"

# EFNY_CONFIGS_DIR names another checkout; the sibling is not used.
setup configs-from-the-variable
mkdir -p "$T/elsewhere/keys" && echo mine >"$T/elsewhere/keys/mine.toml"
export EFNY_CONFIGS_DIR="$T/elsewhere"
go check
expect_rc 0
exists "$D/.efny-configs/keys/mine.toml"
absent "$D/.efny-configs/keys/settings.toml"
configs_env "$D/.efny-configs"

# Device tests get it too.
setup configs-device-tests && echo rule >"$T/rule" && go device-tests
expect_rc 0
exists "$D/.efny-configs/keys/settings.toml"
configs_env "$D/.efny-configs"

# In place on the build host nothing is copied: the checks read the
# configs repo where it is.
setup configs-in-place && export STUB_HOSTNAME=alpha CABBIE_REMOTE_DIR="$W" && go check
expect_rc 0
not_called "rsync"
configs_env "$T/src/configs"
absent "$W/.efny-configs"

# Missing, empty or relative: refused before the lock, the copy or a build.
configs_refused() {
    expect_rc 2
    has "$1"
    not_called "ssh"
    not_called "rsync"
    not_called "cargo"
    absent "$D"
    absent "$D.lock"
}
setup configs-missing && rm -r "$T/src/configs" && go check
configs_refused "error: the configs repo is needed, but $T/src/configs has no keys/: set EFNY_CONFIGS_DIR to its checkout (unset, it is $T/src/configs)"
setup configs-without-keys && rm -r "$T/src/configs/keys" && echo x >"$T/src/configs/keys" && go device-tests
configs_refused "has no keys/: set EFNY_CONFIGS_DIR"
setup configs-variable-names-nothing && export EFNY_CONFIGS_DIR="$T/nowhere" && go check
configs_refused "error: the configs repo is needed, but $T/nowhere has no keys/"
setup configs-variable-empty && export EFNY_CONFIGS_DIR= && go check
configs_refused "error: EFNY_CONFIGS_DIR is set but empty: set it to the configs repo's checkout, or unset it to use $T/src/configs"
setup configs-variable-relative && export EFNY_CONFIGS_DIR=configs && go check
configs_refused "error: EFNY_CONFIGS_DIR must be an absolute path: 'configs'"
