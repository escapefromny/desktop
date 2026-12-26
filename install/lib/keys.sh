# The keys part (cabbie's Mac keys): deciding whether it is wanted, the
# checks it makes before anything changes, and its files. Sourced by
# install/install.sh, which sets everything used here; not run on its own
# and not installed. Removing it is in keys-remove.sh.

# Whether an earlier install left any of the keys part on this machine:
# cabbie's binary or unit, its keymaps, its udev rule, uinput.conf or
# hid_apple options still byte for byte cabbie's, or its quirks block.
# These are what removal removes; a rule or options file someone changed
# is what it keeps, and does not count, so a plain install after an
# uninstall or --without-keys that kept one leaves the keys out (MR-14).
keys_present() {
    for path in "$CABBIE_EXE" "$CABBIE_UNIT" "$KEYS"; do
        present "$dest$path" && return 0
    done
    [ -f "$dest$RULE" ] && cmp -s "$here/70-cabbie-input.rules" "$dest$RULE" && return 0
    [ -f "$dest$MODULES" ] && cmp -s "$here/uinput.conf" "$dest$MODULES" && return 0
    [ -f "$dest$MODPROBE" ] && cmp -s "$here/hid-apple.conf" "$dest$MODPROBE" && return 0
    # A quirks file it cannot read may hold the block: counted as present,
    # so that quirks_to_tmp refuses it.
    [ -f "$dest$QUIRKS" ] && { [ ! -r "$dest$QUIRKS" ] || grep -qxF "$BEGIN" "$dest$QUIRKS"; } && return 0
    return 1
}

# Sets $keys (1: install or upgrade the keys part, 0: leave it out) and
# $keys_remove (1: an earlier install is to be removed), from the option
# and what is installed, and says which it is.
decide_keys() {
    keys_remove=0
    if keys_present; then had=1; else had=0; fi
    case $keys_opt:$had in
        with-keys:*)
            keys=1
            echo "# Mac keys: install (--with-keys)"
            ;;
        without-keys:1)
            keys=0
            keys_remove=1
            echo "# Mac keys: remove the earlier install (--without-keys)"
            ;;
        without-keys:0)
            keys=0
            echo "# Mac keys: not installed, and left out (--without-keys)"
            ;;
        :1)
            keys=1
            echo "# Mac keys: installed, so upgraded (--without-keys removes them)"
            ;;
        *)
            keys=0
            echo "# Mac keys: not installed, and left out (--with-keys adds them)"
            ;;
    esac
}

# Whether a modules-load.d file lists uinput (one module per line; # and ;
# start comments).
loads_uinput() {
    grep -Eq '^[[:space:]]*uinput[[:space:]]*$' "$1"
}

# What to do with the modules file: `install` it (absent, or cabbie's own),
# or `keep` someone else's that already loads uinput. Refuses, before
# anything has been changed, a file of someone else's that does not.
modules_plan() {
    if [ ! -e "$dest$MODULES" ] || cmp -s "$here/uinput.conf" "$dest$MODULES"; then
        echo install
    elif loads_uinput "$dest$MODULES"; then
        echo keep
    else
        die "$MODULES exists, is not cabbie's and does not load uinput; add a \`uinput\` line to it, or move it aside, then run this again"
    fi
}

# Everything the keys part refuses before anything has been built or
# changed.
check_keys() {
    modules=$(modules_plan) || exit 1
    quirks_to_tmp
    check_keys_data
}

# Runs the cabbie just built on the keys data, before anything changes.
check_keys_with_cabbie() {
    if [ "$dry" = 1 ]; then
        echo "# check the keys data: $build/cargo/release/cabbie check $configs/keys (after the build, which a dry run does not do)"
        return
    fi
    echo "# check the keys data: $build/cargo/release/cabbie check $configs/keys"
    "$build/cargo/release/cabbie" check "$configs/keys" >/dev/null ||
        die "the keys data in $configs/keys does not load (errors above); nothing was changed"
}

# cabbie's files, the keys tree aside (see install_tree).
install_keys_files() {
    run $sudo install -D -m 0755 "$build/cargo/release/cabbie" "$dest$CABBIE_EXE"
    run $sudo install -D -m 0644 "$here/70-cabbie-input.rules" "$dest$RULE"
    if [ "$modules" = install ]; then
        run $sudo install -D -m 0644 "$here/uinput.conf" "$dest$MODULES"
    else
        echo "kept: $MODULES is not cabbie's, and already loads uinput; left as it is"
    fi
    install_modprobe
    [ ! -s "$tmp" ] || echo >>"$tmp"
    { echo "$BEGIN"; cat "$here/cabbie.quirks"; echo "$END"; } >>"$tmp"
    echo "# merge cabbie's section into $QUIRKS"
    run $sudo install -D -m 0644 "$tmp" "$dest$QUIRKS"
    run $sudo install -D -m 0644 "$here/cabbie.service" "$dest$CABBIE_UNIT"
}

# The keys part's steps on the running system, after the user manager has
# been reloaded. GNOME settings and keyboard-enabled come after the
# extension is in place (see do_install).
keys_live() {
    live sudo udevadm control --reload
    live sudo udevadm trigger --subsystem-match=input
    live sudo udevadm trigger --sysname-match=uinput
    live sudo modprobe uinput
    set_fnmode 1
    refresh_initramfs "$conf_written"
    live systemctl --user enable cabbie.service
    # As for snake: a running cabbie would keep the old binary, and read
    # the new keys tree with it, until it restarts; one that is not running
    # is left for the next login.
    live systemctl --user try-restart cabbie.service
}
