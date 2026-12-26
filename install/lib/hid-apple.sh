# The hid_apple steps of the keys part: cabbie's modprobe.d options,
# fnmode on the running module, and the initramfs that may load it at boot.
# Sourced by install/install.sh, which sets everything used here; not run
# on its own and not installed.

# Installs cabbie's options file when it is absent or differs (the name is
# cabbie's, so whatever it holds is replaced), and records in $conf_written
# whether it did.
install_modprobe() {
    if [ -f "$dest$MODPROBE" ] && cmp -s "$here/hid-apple.conf" "$dest$MODPROBE"; then
        echo "unchanged: $MODPROBE"
        conf_written=0
    else
        run $sudo install -D -m 0644 "$here/hid-apple.conf" "$dest$MODPROBE"
        conf_written=1
    fi
}

# Writes $1 to hid_apple's live fnmode, when the module is loaded. The
# driver reads it on every key event, so the change takes effect at once.
# Printed quoted, as it would be typed, rather than through live.
set_fnmode() {
    if [ -e "$FNMODE" ]; then
        step="sudo sh -c 'echo $1 >$FNMODE'"
        if [ -n "$dest" ]; then
            echo "skip (DESTDIR): $step"
        else
            echo "+ $step"
            [ "$dry" = 1 ] || sudo sh -c "echo $1 >$FNMODE"
        fi
    else
        echo "# hid_apple is not loaded; $MODPROBE applies when it is"
    fi
}

# refresh_initramfs <written>: rebuilds the running kernel's initramfs when
# it holds hid_apple, which then loads from there at boot with the copy of
# modprobe.d made when the initramfs was built; and then only when cabbie's
# options file was just written or removed (<written> is 1), or the
# initramfs lacks it. update-initramfs -u rebuilds the newest kernel's,
# the one that normally boots next. A missing tool or image is a note, not
# a failure. DESTDIR, and a dry run that would need sudo to read the image
# (it is root's alone on Ubuntu), only print the step.
refresh_initramfs() {
    if [ -n "$dest" ]; then
        echo "skip (DESTDIR): sudo update-initramfs -u (if $INITRD holds hid_apple)"
        return
    fi
    for tool in lsinitramfs update-initramfs; do
        if ! (PATH=$PATH:/usr/sbin:/sbin && command -v "$tool" >/dev/null); then
            echo "note: no $tool, so the initramfs was not checked for hid_apple; if it loads hid_apple, rebuild it so the fnmode setting survives a reboot"
            return
        fi
    done
    if [ ! -e "$INITRD" ]; then
        echo "note: no $INITRD, so there is no initramfs to check for hid_apple"
        return
    fi
    reader=
    [ -r "$INITRD" ] || reader=sudo
    if [ -n "$reader" ] && [ "$dry" = 1 ]; then
        echo "# if $INITRD holds hid_apple (reading it needs sudo, which a dry run does not use):"
        echo "+ sudo update-initramfs -u"
        return
    fi
    if ! listing=$($reader lsinitramfs "$INITRD"); then
        echo "note: could not list $INITRD; if it holds hid_apple, run \`sudo update-initramfs -u\` so the fnmode setting survives a reboot"
        return
    fi
    if ! printf '%s\n' "$listing" | grep -q '/hid-apple\.ko'; then
        echo "# $INITRD does not hold hid_apple, so it needs no rebuild"
    elif [ "$1" = 1 ]; then
        echo "# $INITRD holds hid_apple, with its own copy of modprobe.d: rebuild it"
        live sudo update-initramfs -u
    elif ! printf '%s\n' "$listing" | grep -q "etc/modprobe\.d/${MODPROBE##*/}\$"; then
        echo "# $INITRD holds hid_apple but not $MODPROBE: rebuild it"
        live sudo update-initramfs -u
    else
        echo "# $INITRD holds hid_apple and $MODPROBE is unchanged, so it needs no rebuild"
    fi
}

# Removes cabbie's hid_apple options if they are still cabbie's, and only
# then puts fnmode back to the kernel's default, 3, and rebuilds the
# initramfs that may hold a copy of them.
remove_hid_apple() {
    if [ -e "$dest$MODPROBE" ] && cmp -s "$here/hid-apple.conf" "$dest$MODPROBE"; then
        run $sudo rm -f "$dest$MODPROBE"
        set_fnmode 3
        refresh_initramfs 1
    else
        remove_if_ours "$MODPROBE" "$here/hid-apple.conf"
    fi
}
