# Stopping snake's and cabbie's user units before their files go.
# Sourced by install/install.sh, which sets everything used here; not run
# on its own and not installed.

# stop_unit <unit>: stops and disables the unit, or refuses, before
# anything has been removed, when the user service manager cannot be
# reached or will not stop it: removing the files from under a running
# daemon would leave it running (cabbie holding the keyboards it grabbed)
# with a dangling enable link. A unit whose file systemd no longer knows
# (LoadState=not-found) may still be running, so it is stopped by name,
# and its enable link, if any, is cleared on a best-effort basis. Dry runs
# and DESTDIR only plan the usual step, asking the user manager nothing.
stop_unit() {
    if [ -n "$dest" ] || [ "$dry" = 1 ]; then
        live systemctl --user disable --now "$1"
        return
    fi
    props=$(systemctl --user show --property=LoadState --property=ActiveState "$1") ||
        die "cannot reach the user service manager (systemctl --user); nothing was removed"
    load=
    active=
    for prop in $props; do
        case $prop in
            LoadState=*) load=${prop#*=} ;;
            ActiveState=*) active=${prop#*=} ;;
        esac
    done
    if [ "$load" != not-found ]; then
        run systemctl --user disable --now "$1" ||
            die "could not stop and disable $1; nothing was removed (if its unit file was deleted, run \`systemctl --user daemon-reload\` and try again)"
        return
    fi
    echo "absent: systemd has no unit file for $1"
    case $active in
        inactive | failed | "") ;;
        *)
            run systemctl --user stop "$1" ||
                die "could not stop $1, which is $active; nothing was removed"
            ;;
    esac
    # systemd exits 1 here for a unit with no file whether or not it removed
    # a link, so the status says nothing either way; its message is shown.
    run systemctl --user disable "$1" ||
        echo "note: systemctl could not disable $1, as expected once its unit file is gone; continuing"
}
