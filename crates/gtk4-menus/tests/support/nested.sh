#!/bin/sh
# A nested, headless GNOME Shell for gtk4-menus' integration tests
# (tests/nested.rs), with its own session and system buses and nothing of
# the owner's session (rule R3): an empty D-Bus service dir (nothing is
# bus-activated), a keyfile GSettings backend under <dir>, and one
# extension, the test probe next to this script, by read-only symlink.
# After the spike's spikes/gtk4-inject/scripts/nested.sh.
#
#   nested.sh up <dir>      start the buses and the shell (one session)
#   nested.sh env <dir>     print the environment for apps, one K=V a line
#   nested.sh down <dir>    TERM, then KILL, the whole session
#
# NESTED_SHELL_ENV="K=V ..." in the environment of `up` goes to the shell
# alone (the module loaded into gnome-shell itself). Every process runs
# under `timeout ${NESTED_LIMIT:-300}`, so the session ends by itself even
# if its caller dies without `down`.
#
# <dir> must be short (unix socket paths); everything lives under it.
set -eu
cmd=$1 N=$2
HERE=$(cd "$(dirname "$0")" && pwd)
PROBE=probe@gtk4-menus.escapefromny
WL=wl-gtk4menus

appenv() {
    cat <<EOF
PATH=/usr/bin:/bin
LANG=C.UTF-8
HOME=$N/home
XDG_CONFIG_HOME=$N/cfg
XDG_DATA_HOME=$N/data
XDG_CACHE_HOME=$N/cache
XDG_RUNTIME_DIR=$N/run
DBUS_SESSION_BUS_ADDRESS=unix:path=$N/run/bus
DBUS_SYSTEM_BUS_ADDRESS=unix:path=$N/run/sys
GIO_USE_VFS=local
GIO_USE_VOLUME_MONITOR=unix
XDG_SESSION_TYPE=wayland
XDG_CURRENT_DESKTOP=GNOME
GSETTINGS_BACKEND=keyfile
WAYLAND_DISPLAY=$WL
GDK_BACKEND=wayland
GTK_A11Y=none
EOF
}

busconf() { # kind socket
    cat <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>$1</type>
  <listen>unix:path=$N/run/$2</listen>
  <auth>EXTERNAL</auth>
  <servicedir>$N/svc</servicedir>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF
}

waitfor() { # path seconds
    i=0
    while [ ! -e "$1" ] && [ $i -lt $(($2 * 10)) ]; do
        sleep 0.1
        i=$((i + 1))
    done
    [ -e "$1" ]
}

case $cmd in
up)
    mkdir -p "$N/home" "$N/cfg/glib-2.0/settings" "$N/data/gnome-shell/extensions" \
        "$N/cache" "$N/run" "$N/svc" "$N/log"
    chmod 700 "$N/run"
    busconf session bus > "$N/bus.conf"
    busconf system sys > "$N/sys.conf"
    ln -sfn "$HERE/$PROBE" "$N/data/gnome-shell/extensions/$PROBE"
    cat > "$N/cfg/glib-2.0/settings/keyfile" <<EOF
[org/gnome/shell]
enabled-extensions=['$PROBE']
disable-user-extensions=false
EOF
    # One session (setsid) for everything: `down` kills it as a group.
    setsid sh "$0" _session "$N" < /dev/null > "$N/log/session.log" 2>&1 &
    waitfor "$N/run/shell-started" 30 || { echo "nested session did not come up" >&2; cat "$N/log/session.log" >&2; exit 1; }
    echo "up: group $(cat "$N/sid")"
    ;;
_session)
    echo $$ > "$N/sid"
    E="timeout ${NESTED_LIMIT:-300} env -i $(appenv | tr '\n' ' ')"
    $E dbus-daemon --config-file="$N/bus.conf" --nofork --nopidfile > "$N/log/bus.log" 2>&1 &
    $E dbus-daemon --config-file="$N/sys.conf" --nofork --nopidfile > "$N/log/sys.log" 2>&1 &
    waitfor "$N/run/bus" 5 && waitfor "$N/run/sys" 5 || { echo "buses did not start"; exit 1; }
    # shellcheck disable=SC2086
    $E ${NESTED_SHELL_ENV:-} /usr/bin/gnome-shell --headless --wayland --no-x11 --wayland-display=$WL \
        --virtual-monitor 1280x800 > "$N/log/shell.log" 2>&1 &
    waitfor "$N/run/$WL" 20 || { echo "shell did not start"; exit 1; }
    : > "$N/run/shell-started"
    wait
    ;;
env)
    appenv
    ;;
down)
    [ -f "$N/sid" ] || exit 0
    sid=$(cat "$N/sid")
    kill -TERM -- "-$sid" 2> /dev/null || true
    i=0
    while kill -0 -- "-$sid" 2> /dev/null && [ $i -lt 30 ]; do
        sleep 0.1
        i=$((i + 1))
    done
    kill -KILL -- "-$sid" 2> /dev/null || true
    # Anything that left the group (ibus-daemon setsid's itself) carries
    # XDG_RUNTIME_DIR=$N/run.
    for p in $(grep -lsz "^XDG_RUNTIME_DIR=$N/run\$" /proc/[0-9]*/environ | cut -d/ -f3); do
        kill -KILL "$p" 2> /dev/null || true
    done
    rm -f "$N/sid"
    echo "down: group $sid"
    ;;
esac
