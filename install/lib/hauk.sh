# Hauk (crates/hauk), which GNOME Shell loads for the menu bar: the
# extension has GIO load the modules in $HAUK_DIR, the one place it looks
# in, so nothing else goes there. Sourced by install/install.sh, which sets
# everything used here; not run on its own and not installed.

HAUK_LIB=libhauk.so
HAUK_DIR=${HAUK_SO%/*}

# The hidden name the new library is staged under, beside the installed one,
# so the rename below stays on one file system. GIO loads lib*.so alone.
hauk_new() {
    echo "$HAUK_DIR/.$HAUK_LIB.new"
}

# Refuses, after the build, a build that made no library.
check_hauk_built() {
    [ "$dry" = 1 ] || [ -f "$build/cargo/release/$HAUK_LIB" ] ||
        die "the build made no $build/cargo/release/$HAUK_LIB; nothing was changed"
}

# Replaces $HAUK_SO with the one built in $build. The running GNOME Shell
# has the old one mapped, and writing into that file would crash it, and
# the session with it. So the new one is staged beside it and renamed over
# it: the shell keeps the inode it loaded, and the next login has the new
# one. A failed copy or rename leaves $HAUK_SO as it was.
install_hauk() {
    new=$(hauk_new)
    echo "# replace $HAUK_SO with the one built in $build"
    run $sudo rm -f "$dest$new"
    if ! run $sudo install -D -m 0644 "$build/cargo/release/$HAUK_LIB" "$dest$new"; then
        $sudo rm -f "$dest$new"
        die "copying $HAUK_LIB to $new failed; $HAUK_SO was left as it was"
    fi
    # -T: a directory at the path is an error, not somewhere to move into.
    if ! run $sudo mv -fT "$dest$new" "$dest$HAUK_SO"; then
        $sudo rm -f "$dest$new"
        die "moving the new $HAUK_LIB into $HAUK_SO failed; it was left as it was"
    fi
}

# Removes the library, any staged copy an interrupted install left, and its
# directory and /usr/local/lib/escapefromny if nothing else is in them. The
# running shell keeps what it loaded until the session ends.
remove_hauk() {
    run $sudo rm -f "$dest$HAUK_SO" "$dest$(hauk_new)"
    entry=$HAUK_LIB
    for dir in "$HAUK_DIR" "${HAUK_DIR%/*}"; do
        [ -d "$dest$dir" ] && only_holds "$dest$dir" "$entry" || return 0
        run $sudo rmdir "$dest$dir" || die "could not remove $dir"
        entry=${dir##*/}
    done
}
