# The GNOME Shell extension, in the user's extensions directory, where
# `just install` in extension/ used to put it, so an upgrade replaces that
# copy in place. Sourced by install/install.sh, which sets everything used
# here; not run on its own and not installed. The extension is the user's:
# no sudo.

# Replaces the installed extension with the one built in $build. The old
# one is moved into $build (removed when the run exits) and put back if
# the copy fails.
install_extension() {
    echo "# replace the extension $EXT with the one built in $build/extension"
    run mkdir -p "$dest$EXTENSIONS"
    if present "$dest$EXT"; then
        run mv "$dest$EXT" "$build/extension.old"
    fi
    if ! run cp -R "$build/extension" "$dest$EXT"; then
        rm -rf "$dest$EXT"
        if present "$build/extension.old"; then
            mv "$build/extension.old" "$dest$EXT"
        fi
        die "copying the extension to $EXT failed; the previous one, if any, was put back"
    fi
}

# Turns the extension on. GNOME Shell on Wayland loads the new code at the
# next login; a failure here is a note, not an error, since every file is
# in place by now.
enable_extension() {
    if [ -n "$dest" ]; then
        live gnome-extensions enable "$UUID"
    elif ! run gnome-extensions enable "$UUID"; then
        echo "note: gnome-extensions could not enable $UUID (above); log out and back in, then run \`gnome-extensions enable $UUID\`"
    fi
}

# Turns the extension off, then runs the window buttons' reset, which undoes
# what they changed (gtk.css import lines, Flatpak overrides, the button
# layout). A failed reset refuses before anything is removed, so it can be
# run again once the cause is fixed.
reset_extension() {
    reset=$EXT/window-buttons/reset.js
    if [ -n "$dest" ]; then
        live gnome-extensions disable "$UUID"
    elif ! run gnome-extensions disable "$UUID"; then
        echo "note: gnome-extensions could not disable $UUID (above); continuing"
    fi
    if [ ! -f "$dest$reset" ]; then
        echo "absent: $reset"
    elif [ -n "$dest" ]; then
        live gjs -m "$reset"
    else
        run gjs -m "$reset" ||
            die "the window buttons' reset failed (above); nothing was removed: fix the cause and run this again"
    fi
}

remove_extension() {
    if present "$dest$EXT"; then
        run rm -rf "$dest$EXT"
    else
        echo "absent: $EXT"
    fi
}
