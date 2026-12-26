# The menu bar program, efny-menubar (crates/menubar), which the extension's
# host starts from $EFNY_MENUBAR_EXE, the one path it looks in. Sourced by
# install/install.sh, which sets everything used here; not run on its own
# and not installed.

# The hidden name the new binary is staged under, beside the installed one,
# so the rename below stays on one file system.
menubar_new() {
    echo "$(dirname "$EFNY_MENUBAR_EXE")/.efny-menubar.new"
}

# Replaces $EFNY_MENUBAR_EXE with the one built in $build. The menu bar may be
# running: an install under a running menu bar is the normal upgrade.
# So the new binary is staged beside the old one and renamed over it: the
# path never names a partial file, a running menu bar keeps the inode it
# started from, and the next start runs the new one. A failed copy or
# rename removes the staged file and leaves $EFNY_MENUBAR_EXE as it was.
install_menubar() {
    new=$(menubar_new)
    echo "# replace $EFNY_MENUBAR_EXE with the one built in $build"
    run $sudo rm -f "$dest$new"
    if ! run $sudo install -D -m 0755 "$build/cargo/release/efny-menubar" "$dest$new"; then
        $sudo rm -f "$dest$new"
        die "copying efny-menubar to $new failed; $EFNY_MENUBAR_EXE was left as it was"
    fi
    # -T: a directory at the path is an error, not somewhere to move into.
    if ! run $sudo mv -fT "$dest$new" "$dest$EFNY_MENUBAR_EXE"; then
        $sudo rm -f "$dest$new"
        die "moving the new efny-menubar into $EFNY_MENUBAR_EXE failed; it was left as it was"
    fi
}

# Removes the binary and any staged copy an interrupted install left. A
# running menu bar keeps its inode until it exits; the extension, disabled
# before this, stops it.
remove_menubar() {
    run $sudo rm -f "$dest$EFNY_MENUBAR_EXE" "$dest$(menubar_new)"
}
