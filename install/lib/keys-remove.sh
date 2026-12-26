# Removing the keys part: what install added, and only that. Used by
# uninstall and by install --without-keys. Sourced by install/install.sh,
# which sets everything used here; not run on its own and not installed.

# Removes a file only if it still is the one the keys part installed.
remove_if_ours() {
    if [ ! -e "$dest$1" ]; then
        echo "absent: $1"
    elif cmp -s "$2" "$dest$1"; then
        run $sudo rm -f "$dest$1"
    else
        echo "kept: $1 differs from cabbie's $(basename "$2"); remove it by hand if it is no longer needed"
    fi
}

# cabbie's files once its unit is stopped (stop_unit cabbie.service): the
# unit, the binary, the rule, the modules file, the hid_apple options and
# the quirks block. The keys tree goes with the data (remove_data), or on
# its own (remove_tree keys). $tmp must hold the quirks file without
# cabbie's block (quirks_to_tmp), which the caller made before anything
# was stopped.
remove_keys_files() {
    run $sudo rm -f "$dest$CABBIE_EXE"
    remove_if_ours "$RULE" "$here/70-cabbie-input.rules"
    remove_if_ours "$MODULES" "$here/uinput.conf"
    remove_hid_apple
    if [ -f "$dest$QUIRKS" ]; then
        echo "# remove cabbie's section from $QUIRKS"
        if [ -s "$tmp" ]; then
            run $sudo install -m 0644 "$tmp" "$dest$QUIRKS"
        else
            run $sudo rm -f "$dest$QUIRKS"
        fi
    fi
}

# install --without-keys over an earlier keys install: stop cabbie, remove
# its files and keymaps, reload udev and the user manager. The two GNOME
# settings are reset at the end of the run (gnome_settings_reset); the
# extension's keyboard-enabled stays as it is.
remove_keys() {
    stop_unit cabbie.service
    run $sudo rm -f "$dest$CABBIE_UNIT"
    live systemctl --user daemon-reload
    remove_keys_files
    remove_tree keys
    live sudo udevadm control --reload
}
