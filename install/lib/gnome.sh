# The user's GNOME settings the keys part applies. Sourced by
# install/install.sh, which sets everything used here; not run on its own
# and not installed.
#
#   org.gnome.mutter overlay-key = ''
#       Physical Ctrl is Super in GUI apps, so otherwise every lone Ctrl
#       tap would open the overview.
#   org.gnome.shell.keybindings toggle-overview = ['<Shift><Control>space']
#       The launcher's default target: Cmd-Space emits Shift-Ctrl-Space.
#   the extension's keyboard-enabled ("Enable Mac keys")
#       true with --with-keys; with no keys option, when the keys are kept,
#       true only if it has no user value (its schema default is false, so
#       a machine that never wrote it would otherwise lose its Mac keys on
#       upgrade), and an explicit user value, true or false, is left alone;
#       never written with --without-keys. Its schema is read from the
#       installed extension.
#
# Removing the keys part (uninstall, install --without-keys) resets the
# first two where they still hold these values, and leaves keyboard-enabled
# alone.

# gsettings, with --schemadir "$schemadir" when that is set.
gs() {
    if [ -n "$schemadir" ]; then
        gsettings --schemadir "$schemadir" "$@"
    else
        gsettings "$@"
    fi
}

# gs_apply <schemadir or ""> <schema> <key> <value as gsettings prints it>:
# a setting that already has the value is reported and left alone, and a
# dry run reads it and says what would change. Values are compared as
# `gsettings get` prints them. Refuses when gsettings cannot read or write
# the setting.
gs_apply() {
    schemadir=$1
    shift
    if [ -n "$dest" ]; then
        echo "skip (DESTDIR): gsettings ${schemadir:+--schemadir $schemadir }set $1 $2 $3"
        return
    fi
    # A dry run before the extension's first install has no schema to read.
    if [ "$dry" = 1 ] && [ -n "$schemadir" ] && [ ! -f "$schemadir/gschemas.compiled" ]; then
        echo "+ gsettings --schemadir $schemadir set $1 $2 $3"
        return
    fi
    current=$(gs get "$1" "$2") || die "cannot read $1 $2"
    if [ "$current" = "$3" ]; then
        echo "unchanged: $1 $2 is $3"
    elif [ "$dry" = 1 ]; then
        echo "would set: $1 $2 from $current to $3"
    else
        gs set "$1" "$2" "$3" || die "cannot set $1 $2"
        echo "set: $1 $2 from $current to $3"
    fi
}

# The values gnome_settings sets, as `gsettings get` prints them.
OVERLAY_KEY="''"
TOGGLE_OVERVIEW="['<Shift><Control>space']"

gnome_settings() {
    gs_apply "" org.gnome.mutter overlay-key "$OVERLAY_KEY"
    gs_apply "" org.gnome.shell.keybindings toggle-overview "$TOGGLE_OVERVIEW"
}

# gs_reset <schema> <key> <the value gnome_settings sets>: resets a
# setting that still holds that value, giving GNOME's default back, and
# leaves one the user has changed since as it is. A dry run reads it and
# says what it would do. A setting gsettings cannot read or reset is a
# note, not a refusal: it comes last, once the keys part is gone.
gs_reset() {
    schemadir=
    if [ -n "$dest" ]; then
        echo "skip (DESTDIR): gsettings reset $1 $2 (if it is still $3)"
        return
    fi
    if ! current=$(gs get "$1" "$2"); then
        echo "note: cannot read $1 $2 (above), so it was left as it is; if it is still $3, run \`gsettings reset $1 $2\`"
        return
    fi
    if [ "$current" != "$3" ]; then
        echo "unchanged: $1 $2 is $current, not the $3 the Mac keys set, so it was left as it is"
    elif [ "$dry" = 1 ]; then
        echo "would reset: $1 $2 from $3 to GNOME's default"
    elif gs reset "$1" "$2"; then
        echo "reset: $1 $2 from $3 to GNOME's default"
    else
        echo "note: cannot reset $1 $2 (above); it is still $3; run \`gsettings reset $1 $2\`"
    fi
}

# Removing the keys part (uninstall, install --without-keys), after cabbie
# has stopped: Super opens the overview again, as GNOME's own.
gnome_settings_reset() {
    gs_reset org.gnome.mutter overlay-key "$OVERLAY_KEY"
    gs_reset org.gnome.shell.keybindings toggle-overview "$TOGGLE_OVERVIEW"
}

# keyboard-enabled true (--with-keys).
keyboard_enabled() {
    gs_apply "$EXT/schemas" "$SCHEMA" keyboard-enabled true
}

# keyboard-enabled true only where the user never set it: `dconf read`
# prints nothing for a key with no user value. A dry run reads it too and
# prints the write it would make.
keyboard_enabled_if_unset() {
    step="gsettings --schemadir $EXT/schemas set $SCHEMA keyboard-enabled true"
    if [ -n "$dest" ]; then
        echo "skip (DESTDIR): $step (if $KEYBOARD_KEY has no user value)"
        return
    fi
    if ! command -v dconf >/dev/null; then
        echo "note: no dconf, so $KEYBOARD_KEY was not checked for a user value and was left as it is; if Mac keys are off, turn them on in the extension's settings"
        return
    fi
    value=$(dconf read "$KEYBOARD_KEY") || die "cannot read $KEYBOARD_KEY with dconf"
    if [ -n "$value" ]; then
        echo "kept: $KEYBOARD_KEY has the user value $value"
        return
    fi
    echo "# $KEYBOARD_KEY has no user value, and its default may be off: set it"
    run gsettings --schemadir "$EXT/schemas" set "$SCHEMA" keyboard-enabled true ||
        die "cannot set $SCHEMA keyboard-enabled"
}
