#!/bin/sh
# Runs efny-menubar in a headless GNOME Shell with buses and a home of its own,
# beside the real extension and snake, and drives it with a real pointer.
# Nothing touches the live desktop. Results: target/menubar-nested/
#   EFNY   the extension's directory (default: the installed one)
#   SNAKE  the daemon (default: the installed one)
#   BIN    the bar (default: the release build)
#   HAUK   hauk, for HOSTED (default: the release build)
#   HOSTED=1 has this checkout's extension run it in the panel's place
#   FULL=1 with HOSTED=1, leaves the dock, rounded corners and window buttons on
#   DOCK_BIN  the dock, for FULL (default: the release build)
#   DOCK=<folder of an extension that hosts the dock>, runs that beside it
#   GDB=1  logs where the shell crashed, if it does, to shell.log
#   LOOK=light, dark or kde has a portal say that the desktop looks so
#   SOAK=1 only opens and closes menus, 150 times, and watches the memory
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../../.." && pwd)
EFNY=${EFNY:-$HOME/.local/share/gnome-shell/extensions/snake@escapefromny}
SNAKE=${SNAKE:-/usr/local/bin/snake}
BIN=${BIN:-$ROOT/target/release/efny-menubar}
HAUK=${HAUK:-$ROOT/target/release/libhauk.so}
DOCK_BIN=${DOCK_BIN:-$ROOT/target/release/efny-dock}
OUT=$ROOT/target/menubar-nested
[ -z "${HOSTED:-}" ] || [ -f "$HAUK" ] || { echo "build it first: cargo build --release -p hauk" >&2; exit 1; }
[ -z "${FULL:-}" ] || [ -x "$DOCK_BIN" ] || { echo "build it first: cargo build --release -p efny-dock" >&2; exit 1; }
[ -x "$BIN" ] || { echo "build it first: cargo build --release -p efny-menubar" >&2; exit 1; }
N=$(mktemp -d /tmp/emb.XXXX)
rm -rf "$OUT"
mkdir -p "$OUT" "$N/home" "$N/cfg/glib-2.0/settings" "$N/data/gnome-shell/extensions" "$N/cache" "$N/run" "$N/svc"
chmod 700 "$N/run"

conf() { # type socket
    cat <<XML
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>$1</type><listen>unix:path=$N/run/$2</listen><auth>EXTERNAL</auth>
<servicedir>$N/svc</servicedir><policy context="default">
<allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/>
</policy></busconfig>
XML
}
conf session bus > "$N/bus.conf"
conf system sys > "$N/sys.conf"
ln -s "$HERE/probe@menubar" "$N/data/gnome-shell/extensions/probe@menubar"
ln -s "$EFNY" "$N/data/gnome-shell/extensions/snake@escapefromny"
cat > "$N/cfg/glib-2.0/settings/keyfile" <<INI
[org/gnome/shell]
enabled-extensions=['snake@escapefromny', 'probe@menubar']
disable-user-extensions=false
welcome-dialog-last-shown-version='999'
[org/gnome/shell/extensions/escapefromny]
dock-enabled=false
rounded-corners-enabled=false
window-buttons-enabled=false
[org/gnome/desktop/interface]
enable-hot-corners=false
color-scheme='prefer-dark'
INI

if [ "${LOOK:-}" = dark ]; then
    # A colour that only libadwaita can tell of: dock.js looks for it.
    mkdir -p "$N/cfg/gtk-4.0"
    echo ':root { --popover-bg-color: #305070; }' > "$N/cfg/gtk-4.0/gtk.css"
fi

if [ -n "${HOSTED:-}" ]; then
    # The installed one's resources, with this checkout's code in it.
    cp -rL "$EFNY" "$N/efny"
    "$ROOT/extension/node_modules/.bin/tsc" -p "$ROOT/extension/tsconfig.json" --outDir "$N/efny"
    cp "$ROOT"/extension/schemas/*.xml "$N/efny/schemas/"
    glib-compile-schemas --strict "$N/efny/schemas"
    sed -i "s|'/usr/local/bin/efny-menubar'|'$BIN'|" "$N/efny/menubar/program.js"
    grep -q "$BIN" "$N/efny/menubar/program.js"
    sed -i "s|'/usr/local/bin/efny-dock'|'$DOCK_BIN'|" $(grep -rl "'/usr/local/bin/efny-dock'" "$N/efny" --include=*.js)
    # Alone in its directory: the extension has the shell load all of it.
    mkdir "$N/hauk"
    cp "$HAUK" "$N/hauk/"
    sed -i "s|'/usr/local/lib/escapefromny/shell'|'$N/hauk'|" "$N/efny/hauk/index.js"
    rm "$N/data/gnome-shell/extensions/snake@escapefromny"
    ln -s "$N/efny" "$N/data/gnome-shell/extensions/snake@escapefromny"
    sed -i 's/^dock-enabled=false/&\nmenubar-enabled=true/' "$N/cfg/glib-2.0/settings/keyfile"
    [ -z "${FULL:-}" ] || sed -i 's/^dock-enabled=false/dock-show-apps-button=false/; /^rounded-corners-enabled=false/d; /^window-buttons-enabled=false/d; s/^disable-user-extensions=false/&\nfavorite-apps=["org.gnome.TextEditor.desktop"]/' "$N/cfg/glib-2.0/settings/keyfile"
fi

if [ -n "${DOCK:-}" ]; then
    ln -s "$DOCK" "$N/data/gnome-shell/extensions/$(basename "$DOCK")"
    sed -i "s/'probe@menubar'/'probe@menubar', '$(basename "$DOCK")'/" "$N/cfg/glib-2.0/settings/keyfile"
fi

run() {
    timeout 300 env -i PATH=/usr/bin:/bin LANG=C.UTF-8 USER="$(id -un)" HOME="$N/home" XDG_CONFIG_HOME="$N/cfg" \
        XDG_DATA_HOME="$N/data" XDG_CACHE_HOME="$N/cache" XDG_RUNTIME_DIR="$N/run" \
        DBUS_SESSION_BUS_ADDRESS="unix:path=$N/run/bus" DBUS_SYSTEM_BUS_ADDRESS="unix:path=$N/run/sys" \
        GIO_USE_VFS=local GIO_USE_VOLUME_MONITOR=unix XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=GNOME \
        GSETTINGS_BACKEND=keyfile GTK_A11Y=none PROBE_OUT="$OUT" PROBE_BIN="$BIN" PROBE_INDICATOR="$HERE/indicator.py" ${SOAK:+PROBE_SOAK=1} ${HOSTED:+PROBE_HOSTED=1} ${FULL:+PROBE_FULL=1} ${LOOK:+PROBE_LOOK=$LOOK} ${DOCK:+PROBE_DOCK=1} "$@"
}
run dbus-daemon --config-file="$N/bus.conf" --nofork --nopidfile > "$OUT/bus.log" 2>&1 &
run dbus-daemon --config-file="$N/sys.conf" --nofork --nopidfile > "$OUT/sys.log" 2>&1 &
sleep 1
[ -z "${LOOK:-}" ] || run python3 "$HERE/portal.py" "$LOOK" > "$OUT/portal.log" 2>&1 &
run "$SNAKE" > "$OUT/snake.log" 2>&1 &
run ${GDB:+gdb -batch -ex 'handle SIGPIPE SIGUSR1 nostop noprint' -ex run -ex 'bt 40' --args} gnome-shell --headless --wayland --no-x11 --wayland-display=wl-menubar --virtual-monitor 1280x800 > "$OUT/shell.log" 2>&1 &
SHELL_PID=$!

i=0
while ! grep -q '"done": *true' "$OUT/results.json" 2>/dev/null && [ $i -lt 280 ]; do
    kill -0 $SHELL_PID 2>/dev/null || { echo "THE SHELL DIED"; break; }
    sleep 1
    i=$((i + 1))
done
# Everything started here carries this private runtime dir; nothing else does.
for sig in TERM KILL; do
    for p in $(grep -lsz "^XDG_RUNTIME_DIR=$N/run\$" /proc/[0-9]*/environ | cut -d/ -f3); do
        kill -$sig "$p" 2>/dev/null || true
    done
    sleep 1
done
rm -rf "$N"
if [ -n "${HOSTED:-}" ]; then
    n=$(grep -c "hauk.*is on the wall" "$OUT/shell.log" || true)
    [ "$n" = 1 ] || { echo "FAIL | hauk started $n times, not once"; exit 1; }
    echo "PASS | the extension has the shell load hauk, once"
fi
python3 - "$OUT/results.json" <<'PY'
import json, sys
r = json.load(open(sys.argv[1]))
for x in r["results"]:
    print("PASS" if x["ok"] else "FAIL", "|", x["name"], "|", x["detail"][:300])
failed = sum(not x["ok"] for x in r["results"])
print("done:", r["done"], "failed:", failed, "of", len(r["results"]))
sys.exit(bool(failed) or not r["done"])
PY
