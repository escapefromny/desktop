# The settings app, efny-settings (crates/settings), launched from its
# desktop entry and from the menu bar's skull menu via $EFNY_SETTINGS_EXE.
# Sourced by install/install.sh, which sets everything used here; not run
# on its own and not installed.

SETTINGS_ICON_SIZES="16 32 48 64 128 256 512"

# The hidden name the new binary is staged under, beside the installed one,
# so the rename below stays on one file system.
settings_new() {
    echo "$(dirname "$EFNY_SETTINGS_EXE")/.efny-settings.new"
}

# Replaces $EFNY_SETTINGS_EXE with the one built in $build, then installs
# its desktop entry. The app may be running during an upgrade: staging the
# new binary beside the old one and renaming over it ensures the path never
# names a partial file, a running instance keeps the inode it started from,
# and the next launch runs the new one. A failed copy or rename removes the
# staged file and leaves $EFNY_SETTINGS_EXE as it was.
install_settings() {
    new=$(settings_new)
    echo "# replace $EFNY_SETTINGS_EXE with the one built in $build"
    run $sudo rm -f "$dest$new"
    if ! run $sudo install -D -m 0755 "$build/cargo/release/efny-settings" "$dest$new"; then
        $sudo rm -f "$dest$new"
        die "copying efny-settings to $new failed; $EFNY_SETTINGS_EXE was left as it was"
    fi
    # -T: a directory at the path is an error, not somewhere to move into.
    if ! run $sudo mv -fT "$dest$new" "$dest$EFNY_SETTINGS_EXE"; then
        $sudo rm -f "$dest$new"
        die "moving the new efny-settings into $EFNY_SETTINGS_EXE failed; it was left as it was"
    fi
    run $sudo install -D -m 0644 "$here/org.escapefromny.Settings.desktop" "$dest$SETTINGS_DESKTOP"
    for size in $SETTINGS_ICON_SIZES; do
        run $sudo install -D -m 0644 "$here/icons/settings-$size.png" \
            "$dest$SETTINGS_ICONS/${size}x$size/apps/org.escapefromny.Settings.png"
    done
}

# Removes the binary, any staged copy an interrupted install left, the
# desktop entry, and the hicolor icons.
remove_settings() {
    run $sudo rm -f "$dest$EFNY_SETTINGS_EXE" "$dest$(settings_new)" "$dest$SETTINGS_DESKTOP"
    for size in $SETTINGS_ICON_SIZES; do
        run $sudo rm -f "$dest$SETTINGS_ICONS/${size}x$size/apps/org.escapefromny.Settings.png"
    done
}
