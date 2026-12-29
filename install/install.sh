#!/bin/sh
# Installs or removes EscapeFromNY on this machine: snake (the menu daemon)
# and its systemd user unit, the GNOME Shell extension, the dock program
# efny-dock and menu bar program efny-menubar that the extension runs, the
# settings app efny-settings and its desktop entry, the data snapshot from
# the configs repository (menus, accelerator tables, borders), and, as
# an option, the Mac keys: cabbie with its keymaps, udev rule, uinput,
# hid_apple's fnmode, libinput quirk, user unit and two GNOME settings;
# as another, the GTK 4 menus: a GIO module and the environment.d file
# that loads it into GTK 4 apps once all the user's sessions have ended
# (or after a reboot; with linger, after a reboot).
# See install/README.md. The steps live in lib/, which this script sources.
#
# Usage: sh install/install.sh install|uninstall [--dry-run] [--with-keys|--without-keys]
#            [--with-gtk4-menus|--without-gtk4-menus]
#
#   --dry-run       print every command that would change something, and
#                   run none of them; nothing is built
#   --with-keys     install the Mac keys and turn them on
#   --without-keys  leave the Mac keys out, removing an earlier install
#   (neither)       keep the Mac keys as they are: upgraded if installed,
#                   left out if not
#   --with-gtk4-menus     install the GTK 4 menus GIO module and its
#                         environment.d file (effective once all your
#                         sessions have ended, or after a reboot)
#   --without-gtk4-menus  leave them out, removing an earlier install
#   (neither)             keep them as they are, as for the keys, except
#                         that the module without its environment.d file
#                         stays turned off
#
# uninstall removes every part that is installed and takes neither option.
#
# Environment:
#   EFNY_CONFIGS_DIR  the configs checkout the data comes from, an
#                     absolute path (default: configs/ next to this
#                     repository)
#   DESTDIR           stage the files under this directory instead of /,
#                     without sudo, and skip everything that acts on the
#                     running system (systemctl, udevadm, modprobe,
#                     hid_apple's fnmode, update-initramfs, gsettings,
#                     gnome-extensions, gjs)
#
# It builds snake, efny-dock, efny-menubar, efny-settings, hauk, cabbie and the
# extension itself, from this checkout, into a new directory under
# ~/.cache/escapefromny that it removes when it exits, so it never installs
# another checkout's build.
# Run it as your own user, not with sudo: it calls sudo for the system files,
# and the units, the extension and the settings belong to the user.
set -eu

# --- paths (tests move these under a scratch root) ---
SNAKE_EXE=/usr/local/bin/snake
SNAKE_UNIT=/usr/local/lib/systemd/user/snake.service
CABBIE_EXE=/usr/local/bin/cabbie
CABBIE_UNIT=/usr/local/lib/systemd/user/cabbie.service
# The dock and menu bar programs; the extension's hosts run them from these paths only.
EFNY_DOCK_EXE=/usr/local/bin/efny-dock
EFNY_MENUBAR_EXE=/usr/local/bin/efny-menubar
# Hauk, which the extension has GNOME Shell load, alone in its directory.
HAUK_SO=/usr/local/lib/escapefromny/shell/libhauk.so
# The settings app, its desktop entry, and its hicolor icons.
EFNY_SETTINGS_EXE=/usr/local/bin/efny-settings
SETTINGS_DESKTOP=/usr/local/share/applications/org.escapefromny.Settings.desktop
SETTINGS_ICONS=/usr/local/share/icons/hicolor
# The data snapshot. snake reads menus/, accels/ and borders/ here, cabbie
# keys/ (SHIPPED_ROOT in crates/cabbie-config/src/lib.rs); tests hold
# these to the readers.
SHARE=/usr/share/escapefromny
RULE=/etc/udev/rules.d/70-cabbie-input.rules
MODULES=/etc/modules-load.d/uinput.conf
MODPROBE=/etc/modprobe.d/cabbie-hid-apple.conf
QUIRKS=/etc/libinput/local-overrides.quirks
# hid_apple's live setting, there only while the module is loaded, and the
# running kernel's initramfs, which may load hid_apple with its own copy of
# modprobe.d.
FNMODE=/sys/module/hid_apple/parameters/fnmode
INITRD=/boot/initrd.img-$(uname -r)
# The GTK 4 menus module, alone in the directory GIO_EXTRA_MODULES names,
# and the system environment.d directories, read for other settings of
# GIO_EXTRA_MODULES (environment.d(5)).
GTK4_SO=/usr/local/lib/escapefromny/gio-modules/libefnygtk4menus.so
ENVD_ETC=/etc/environment.d
ENVD_RUN=/run/environment.d
ENVD_LOCAL=/usr/local/lib/environment.d
ENVD_USR=/usr/lib/environment.d
# --- end paths ---

KEYS=$SHARE/keys
# The json trees snake reads, each replaced whole from the configs checkout.
DATA="menus accels borders"
UUID=snake@escapefromny
SCHEMA=org.gnome.shell.extensions.escapefromny
# keyboard-enabled's dconf path (the schema's path, in extension/schemas/).
KEYBOARD_KEY=/org/gnome/shell/extensions/escapefromny/keyboard-enabled
BEGIN='# cabbie begin'
END='# cabbie end'

usage="usage: sh install/install.sh install|uninstall [--dry-run] [--with-keys|--without-keys] [--with-gtk4-menus|--without-gtk4-menus]"

# die <message> [<exit status, default 1>]
die() {
    echo "error: $1" >&2
    exit "${2:-1}"
}

[ $# -ge 1 ] || die "$usage" 2
action=$1
shift
case $action in
    install | uninstall) ;;
    *) die "$usage" 2 ;;
esac
dry=0
keys_opt=
gtk4_opt=
for arg in "$@"; do
    case $arg in
        --dry-run) [ "$dry" = 0 ] || die "$usage" 2; dry=1 ;;
        --with-keys | --without-keys)
            [ "$action" = install ] && [ -z "$keys_opt" ] || die "$usage" 2
            keys_opt=${arg#--}
            ;;
        --with-gtk4-menus | --without-gtk4-menus)
            [ "$action" = install ] && [ -z "$gtk4_opt" ] || die "$usage" 2
            gtk4_opt=${arg#--}
            ;;
        *) die "$usage" 2 ;;
    esac
done

# CDPATH= keeps cd from looking the directory up in CDPATH, and printing
# where it went, which would end up in $here.
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd -P)
root=$(dirname "$here")
dest=${DESTDIR-}
case $dest in
    "" | /*) ;;
    *) die "DESTDIR must be an absolute path: '$dest'" ;;
esac
while [ "${dest%/}" != "$dest" ]; do
    dest=${dest%/}
done
# DESTDIR=/ (or //) strips to nothing, which would otherwise mean the live
# system, with sudo and every live step.
if [ -z "$dest" ] && [ -n "${DESTDIR-}" ]; then
    die "DESTDIR=$DESTDIR is the live system; leave DESTDIR unset to install or uninstall there"
fi
if [ -z "$dest" ] && [ "$(id -u)" = 0 ]; then
    die "run this as your own user, not as root; it uses sudo where it needs to"
fi
case ${HOME-} in
    /?*) ;;
    *) die "HOME must be set to an absolute path; the extension and the build go under it" ;;
esac
for old in CABBIE_BIN SNAKE_BIN; do
    if eval "[ -n \"\${$old+set}\" ]"; then
        die "$old is set, but this installer builds every binary itself from this checkout, so it never installs another checkout's build; unset $old"
    fi
done
sudo=
[ -n "$dest" ] || sudo=sudo

EXTENSIONS=$HOME/.local/share/gnome-shell/extensions
EXT=$EXTENSIONS/$UUID
# The user's environment.d file for the GTK 4 menus. The generator reads
# ~/.config/environment.d unless the user manager itself has an absolute
# XDG_CONFIG_HOME, which this shell cannot see; see install/README.md.
GTK4_ENV=$HOME/.config/environment.d/60-escapefromny-gtk4-menus.conf
CACHE=${XDG_CACHE_HOME:-$HOME/.cache}
case $CACHE in
    /*) ;;
    *) CACHE=$HOME/.cache ;;
esac
CACHE=$CACHE/escapefromny

. "$here/lib/common.sh"
. "$here/lib/units.sh"
. "$here/lib/build.sh"
. "$here/lib/data.sh"
. "$here/lib/dock.sh"
. "$here/lib/menubar.sh"
. "$here/lib/settings.sh"
. "$here/lib/extension.sh"
. "$here/lib/gnome.sh"
. "$here/lib/hid-apple.sh"
. "$here/lib/keys.sh"
. "$here/lib/keys-remove.sh"
. "$here/lib/gtk4-menus.sh"
. "$here/lib/hauk.sh"
. "$here/lib/main.sh"

if [ "$action" = install ]; then
    do_install
else
    do_uninstall
fi
