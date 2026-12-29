#!/bin/sh
# Runs cabbie's checks on the build host (buildserver), the only host that
# builds or tests cabbie.
#
# Usage: sh scripts/remote.sh check | device-tests
#
#   check         rsync the workspace to the build host and run
#                 scripts/check.sh there: fmt, clippy, tests, the no-tokio
#                 guard and the script self-tests.
#   device-tests  if the build host has the libinput-ignore udev rule, rsync
#                 the workspace and run scripts/device-tests.sh there (every
#                 test in the `device` target, with CABBIE_DEVICE_TESTS=1).
#                 A host without the rule is reported as skipped, which is
#                 not a failure.
#
# Environment:
#   CABBIE_REMOTE_HOST  build host (default: buildserver)
#   CABBIE_REMOTE_USER  whose home on the build host is used, under /home
#                       (default: the user running this)
#   CABBIE_REMOTE_DIR   workspace copy on the build host (default:
#                       ~/build/escapefromny/<name of this
#                       checkout's directory>, so every checkout and worktree
#                       gets its own copy)
#   EFNY_CONFIGS_DIR    the configs repo the tests read (absolute; default:
#                       configs beside this workspace). It must hold keys/;
#                       a run without it is refused before anything starts.
#                       It is copied to <remote dir>/.efny-configs and the
#                       checks run with EFNY_CONFIGS_DIR set to that copy.
#
# Run on the build host itself (its short hostname equals the build host
# name), the script works the same without ssh: it rsyncs locally into the
# remote dir, or runs in place when the workspace already is the remote dir.
#
# The remote dir is locked for the whole run by creating the directory
# <remote dir>.lock, so concurrent runs never test each other's tree. A run
# that finds the lock held is refused. The lock is released on exit,
# including INT, TERM and HUP, and only if this run still owns it. A run
# killed outright (SIGKILL, lost connection) leaves the lock behind; the
# refusal names its owner, and it may be removed by hand once no run is
# using the dir.
#
# rsync runs with --delete, so the remote dir must be absolute, normalized,
# at least three levels deep, outside ~/work (a Syncthing folder
# shared with the Mac), resolve to itself on the build host (no symlink on
# the way, which could lead into that folder), and be either missing, empty
# or an existing cabbie copy (it has scripts/check.sh). Anything else is
# refused.
#
# Only what cabbie's gate needs is synced: the Cargo workspace (snake's
# crate included, as a member), scripts/, tools/, install/ and docs/ but
# its plans and specs, and the configs repo
# (but its .git/) into .efny-configs/. The extension (extension/, with its
# node_modules), any node_modules/ and target/ stay behind.
#
# rsync compares content (--checksum), not size and mtime, and gives every
# file it writes the time of the sync (--no-times): cargo decides what to
# rebuild by mtime, so a changed file copied with its own older mtime (a
# restored file, a cherry-pick, a shared remote dir) would otherwise leave
# the previous build in place and test it. Unchanged files keep their
# mtime, so nothing is rebuilt for nothing.
set -u

IGNORE_RULE=/etc/udev/rules.d/71-cabbie-test-ignore.rules
CONFIGS_COPY=.efny-configs
usage="usage: sh scripts/remote.sh check | device-tests"

die() {
    echo "error: $*" >&2
    exit 2
}

# Single-quotes a word for the build host's shell.
q() {
    printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"
}

[ $# -eq 1 ] || die "$usage"
mode=$1
case $mode in
    check | device-tests) ;;
    *) die "$usage" ;;
esac

remote_user=${CABBIE_REMOTE_USER-$(id -un)}
case $remote_user in
    "" | [-.]* | *[!A-Za-z0-9._-]*) die "invalid CABBIE_REMOTE_USER: '$remote_user'" ;;
esac
REMOTE_CARGO=/home/$remote_user/.cargo/bin/cargo
SYNCED_DIR=/home/$remote_user/work
BUILD_ROOT=/home/$remote_user/build/escapefromny

cd "$(dirname "$0")/.." || die "cannot cd to the workspace root"
root=$(pwd -P)

# The configs repo, found as the tests find it (tools/configs_dir.rs).
default_configs=$(dirname "$root")/configs
if [ -n "${EFNY_CONFIGS_DIR+set}" ]; then
    configs=$EFNY_CONFIGS_DIR
    [ -n "$configs" ] ||
        die "EFNY_CONFIGS_DIR is set but empty: set it to the configs repo's checkout, or unset it to use $default_configs"
    case $configs in
        /*) ;;
        *) die "EFNY_CONFIGS_DIR must be an absolute path: '$configs'" ;;
    esac
else
    configs=$default_configs
fi
[ -d "$configs/keys" ] ||
    die "the configs repo is needed, but $configs has no keys/: set EFNY_CONFIGS_DIR to its checkout (unset, it is $default_configs)"
configs=$(cd -P "$configs" && pwd) || die "cannot resolve $configs"

host=${CABBIE_REMOTE_HOST-buildserver}
if [ -n "${CABBIE_REMOTE_DIR+set}" ]; then
    dir=$CABBIE_REMOTE_DIR
    hint=
else
    dir=$BUILD_ROOT/$(basename "$root")
    hint=" (derived from the checkout directory name; set CABBIE_REMOTE_DIR)"
fi

case $host in
    "" | -* | *[!A-Za-z0-9._-]*) die "invalid CABBIE_REMOTE_HOST: '$host'" ;;
esac

case $dir in
    /*) ;;
    *) die "CABBIE_REMOTE_DIR must be an absolute path: '$dir'$hint" ;;
esac
case $dir in
    *[!A-Za-z0-9._/-]*) die "CABBIE_REMOTE_DIR may contain only letters, digits and . _ / -: '$dir'$hint" ;;
esac
case $dir/ in
    *//* | */./* | */../*) die "CABBIE_REMOTE_DIR must be normalized (no //, ., .. or trailing /): '$dir'$hint" ;;
esac
case $dir/ in
    "$SYNCED_DIR"/*) die "CABBIE_REMOTE_DIR must not be under $SYNCED_DIR (a Syncthing folder): '$dir'" ;;
esac
depth=$(printf '%s' "$dir" | tr -cd / | wc -c | tr -d ' ')
[ "$depth" -ge 3 ] || die "CABBIE_REMOTE_DIR must be at least three levels deep: '$dir'"

local_host=$(hostname 2>/dev/null) || local_host=
local_host=${local_host%%.*}
on_build_host=0
[ "$local_host" != "$host" ] || on_build_host=1
in_place=0
if [ "$on_build_host" = 1 ] && [ "$(cd -P "$dir" 2>/dev/null && pwd)" = "$root" ]; then
    in_place=1
fi

qdir=$(q "$dir")
if [ "$in_place" = 1 ]; then
    qconfigs=$(q "$configs")
else
    qconfigs=$(q "$dir/$CONFIGS_COPY")
fi
lock=$dir.lock
qlock=$(q "$lock")
token="pid $$ on ${local_host:-unknown host}, workspace $root, since $(date -u +%Y-%m-%dT%H:%M:%SZ)"
qtoken=$(q "$token")
where=$host:$dir
locked=0

# Runs a shell command on the build host.
on_host() {
    if [ "$on_build_host" = 1 ]; then
        sh -c "$1"
    else
        ssh -o BatchMode=yes -- "$host" "$1"
    fi
}

# Removes the lock if this run took it and still owns it.
release() {
    [ "$locked" = 1 ] || return 0
    locked=0
    on_host "l=$qlock
if [ \"\$(cat \"\$l/owner\" 2>/dev/null)\" = $qtoken ]; then rm -rf \"\$l\"
else echo \"warning: \$l is no longer held by this run; left in place\" >&2; fi" ||
        echo "warning: could not release $host:$lock; remove it once no run is using $dir" >&2
}
trap release EXIT
trap 'exit 130' INT TERM HUP

# Reports the final result and exits: 0 for ok or skipped, 1 otherwise.
finish() {
    echo "==> $mode on $host: $1"
    case $1 in
        ok* | skipped*) exit 0 ;;
        *) exit 1 ;;
    esac
}

# Refuses, on the build host, a remote dir that does not resolve to itself:
# the $SYNCED_DIR check above is textual. Checked on the nearest part of
# the path that exists, before anything is created. Exits 4.
real_dir="d=$qdir; p=\$d
while [ -n \"\$p\" ] && [ ! -d \"\$p\" ] && [ ! -L \"\$p\" ]; do p=\${p%/*}; done
p=\${p:-/}
r=\$(cd -P \"\$p\" 2>/dev/null && pwd) || { echo \"error: \$p, on the way to \$d, cannot be resolved\" >&2; exit 4; }
[ \"\$r\" = \"\$p\" ] || { echo \"error: refusing \$d: \$p resolves to \$r, and a symlink on the way could lead into $SYNCED_DIR (a Syncthing folder); set CABBIE_REMOTE_DIR to a real path\" >&2; exit 4; }"

acquire() {
    echo "==> lock $host:$lock"
    answer=$(on_host "$real_dir
l=$qlock
mkdir -p \"\${l%/*}\" || exit 1
if mkdir \"\$l\" 2>/dev/null; then
    if printf '%s\n' $qtoken >\"\$l/owner\"; then echo acquired; exit 0; fi
    rm -rf \"\$l\"; exit 1
fi
echo \"error: \$l is held by another run: \$(cat \"\$l/owner\" 2>/dev/null || echo owner unknown)\" >&2
echo \"error: remove \$l only if no run is using \${l%.lock}\" >&2
exit 3")
    rc=$?
    if [ "$rc" -eq 0 ] && [ "$answer" = acquired ]; then
        locked=1
        return
    fi
    [ "$rc" -ne 3 ] || finish "FAILED: lock held"
    [ "$rc" -ne 4 ] || finish "FAILED: remote dir"
    finish "FAILED: lock"
}

# Creates the remote dir, refusing to continue if rsync --delete could
# destroy something that is not a cabbie copy, then syncs the workspace.
sync_workspace() {
    if [ "$in_place" = 1 ]; then
        echo "==> running in place in $dir"
        return
    fi
    echo "==> prepare $where"
    on_host "set -e; d=$qdir
if [ -e \"\$d\" ] && [ ! -d \"\$d\" ]; then echo \"error: \$d exists and is not a directory\" >&2; exit 1; fi
mkdir -p \"\$d\"
if [ -n \"\$(ls -A \"\$d\")\" ] && [ ! -f \"\$d/scripts/check.sh\" ]; then
    echo \"error: refusing to rsync --delete into \$d: it is not empty and has no scripts/check.sh\" >&2; exit 1
fi" || finish "FAILED: prepare"
    # Over ssh, in batch mode like every other ssh here, so nothing can
    # prompt in an unattended run.
    if [ "$on_build_host" = 1 ]; then
        dest=$dir/
        set --
    else
        dest=$where/
        set -- -e 'ssh -o BatchMode=yes'
    fi
    echo "==> rsync to $dest"
    rsync "$@" -a --no-times --checksum --delete --exclude /target/ --exclude /.git/ \
        --exclude /extension/ --exclude node_modules/ \
        --exclude /docs/plans/ --exclude /docs/specs/ --exclude "/$CONFIGS_COPY/" ./ "$dest" ||
        finish "FAILED: rsync"
    echo "==> rsync $configs to $dest$CONFIGS_COPY/"
    rsync "$@" -a --no-times --checksum --delete --exclude /.git/ \
        "$configs/" "$dest$CONFIGS_COPY/" ||
        finish "FAILED: rsync"
}

if [ "$mode" = device-tests ]; then
    echo "==> check $host for $IGNORE_RULE"
    state=$(on_host "if [ -f $(q "$IGNORE_RULE") ]; then echo present; else echo absent; fi") ||
        finish "FAILED: could not check for $IGNORE_RULE"
    case $state in
        absent) finish "skipped: $IGNORE_RULE does not exist on $host" ;;
        present) ;;
        *) finish "FAILED: unexpected answer checking for $IGNORE_RULE: '$state'" ;;
    esac
fi

acquire
sync_workspace

if [ "$mode" = check ]; then
    echo "==> scripts/check.sh on $host"
    on_host "cd $qdir && EFNY_CONFIGS_DIR=$qconfigs CARGO=$REMOTE_CARGO sh scripts/check.sh" || finish "FAILED: check"
else
    echo "==> scripts/device-tests.sh on $host"
    on_host "cd $qdir && EFNY_CONFIGS_DIR=$qconfigs CARGO=$REMOTE_CARGO sh scripts/device-tests.sh" || finish "FAILED: device tests"
fi
finish ok
