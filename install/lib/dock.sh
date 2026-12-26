# The dock program, efny-dock (crates/dock), which the extension's dock
# host starts from $EFNY_DOCK_EXE, the one path it looks in. Sourced by
# install/install.sh, which sets everything used here; not run on its own
# and not installed.

# The hidden name the new binary is staged under, beside the installed one,
# so the rename below stays on one file system.
dock_new() {
    echo "$(dirname "$EFNY_DOCK_EXE")/.efny-dock.new"
}

# Replaces $EFNY_DOCK_EXE with the one built in $build. The dock may be
# running: an install under a running dock is the normal upgrade (DP-4).
# So the new binary is staged beside the old one and renamed over it: the
# path never names a partial file, a running dock keeps the inode it
# started from, and the next start runs the new one. A failed copy or
# rename removes the staged file and leaves $EFNY_DOCK_EXE as it was.
install_dock() {
    new=$(dock_new)
    echo "# replace $EFNY_DOCK_EXE with the one built in $build"
    run $sudo rm -f "$dest$new"
    if ! run $sudo install -D -m 0755 "$build/cargo/release/efny-dock" "$dest$new"; then
        $sudo rm -f "$dest$new"
        die "copying efny-dock to $new failed; $EFNY_DOCK_EXE was left as it was"
    fi
    # -T: a directory at the path is an error, not somewhere to move into.
    if ! run $sudo mv -fT "$dest$new" "$dest$EFNY_DOCK_EXE"; then
        $sudo rm -f "$dest$new"
        die "moving the new efny-dock into $EFNY_DOCK_EXE failed; it was left as it was"
    fi
}

# Removes the binary and any staged copy an interrupted install left. A
# running dock keeps its inode until it exits; the extension, disabled
# before this, stops it.
remove_dock() {
    run $sudo rm -f "$dest$EFNY_DOCK_EXE" "$dest$(dock_new)"
}
