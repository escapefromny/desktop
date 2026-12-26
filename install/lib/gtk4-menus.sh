# The GTK 4 menus option: the GIO module (crates/gtk4-menus) that gives
# GTK 4 apps a menubar snake can show, and the user's environment.d file
# that has GIO load it at login. Off unless asked for. Sourced by
# install/install.sh, which sets everything used here; not run on its own
# and not installed.
#
# GIO loads every module in a GIO_EXTRA_MODULES directory that has no
# giomodule.cache, so the module's directory holds the module alone and
# the installer never writes a cache there.

GTK4_LIB=libefnygtk4menus.so
GTK4_DIR=${GTK4_SO%/*}
GTK4_ENV_NAME=${GTK4_ENV##*/}

# The env file's line: the module's directory in front of any value the
# variable already has (environment.d(5)), which is the directory alone
# when nothing else sets it. The plain line is what earlier installs wrote
# when nothing else set it; it still counts as ours, for upgrade and
# removal.
gtk4_conf_plain() {
    echo "GIO_EXTRA_MODULES=$GTK4_DIR"
}

gtk4_conf_prepend() {
    echo "GIO_EXTRA_MODULES=$GTK4_DIR\${GIO_EXTRA_MODULES:+:\$GIO_EXTRA_MODULES}"
}

# Whether the env file is, byte for byte, one this installer writes.
gtk4_env_ours() {
    [ -f "$dest$GTK4_ENV" ] || return 1
    gtk4_conf_plain | cmp -s - "$dest$GTK4_ENV" && return 0
    gtk4_conf_prepend | cmp -s - "$dest$GTK4_ENV"
}

# Whether an earlier install left the option on this machine: the module,
# or the env file still as written. An env file someone changed is one
# removal keeps, so it does not count, as for the keys (MR-14).
gtk4_present() {
    present "$dest$GTK4_SO" || gtk4_env_ours
}

# Sets $gtk4 (1: install or upgrade, 0: leave out) and $gtk4_remove (1: an
# earlier install is to be removed), from the option and what is
# installed, and says which it is. With neither option, the module without
# the env file as written is the option turned off by hand (the TTY
# recovery in install/README.md removes the file): it stays off, and the
# module is left as it is, unlike the keys' "any part present".
decide_gtk4() {
    gtk4_remove=0
    if gtk4_present; then had=1; else had=0; fi
    case $gtk4_opt:$had in
        with-gtk4-menus:*)
            gtk4=1
            echo "# GTK 4 menus: install (--with-gtk4-menus)"
            ;;
        without-gtk4-menus:1)
            gtk4=0
            gtk4_remove=1
            echo "# GTK 4 menus: remove the earlier install (--without-gtk4-menus)"
            ;;
        without-gtk4-menus:0)
            gtk4=0
            echo "# GTK 4 menus: not installed, and left out (--without-gtk4-menus)"
            ;;
        :1)
            if gtk4_env_ours; then
                gtk4=1
                echo "# GTK 4 menus: installed, so upgraded (--without-gtk4-menus removes them)"
            else
                gtk4=0
                if present "$dest$GTK4_ENV"; then
                    why="environment file changed, kept as it is"
                else
                    why="no environment file"
                fi
                echo "# GTK 4 menus: installed, but turned off ($why); left as it is, and --with-gtk4-menus turns it back on"
            fi
            ;;
        *)
            gtk4=0
            echo "# GTK 4 menus: not installed, and left out (--with-gtk4-menus adds them)"
            ;;
    esac
}

# The other environment.d files that set GIO_EXTRA_MODULES, one per line.
# The generator reads them all, sorted by file name whatever their
# directory; /etc/environment comes in as /usr/lib/environment.d's
# 99-environment.conf.
gtk4_other_settings() {
    for dir in "$HOME/.config/environment.d" "$ENVD_ETC" "$ENVD_RUN" "$ENVD_LOCAL" "$ENVD_USR"; do
        for file in "$dest$dir"/*.conf; do
            [ -f "$file" ] && [ "$file" != "$dest$GTK4_ENV" ] || continue
            grep -Eq '^[[:space:]]*GIO_EXTRA_MODULES=' "$file" && echo "$file"
        done
    done
    return 0
}

# Sets $gtk4_conf, the env file's line, always the prepending one, and
# says which other files set the variable. A file read after ours
# replaces our value unless it keeps the earlier one; that gets a note.
plan_gtk4() {
    gtk4_conf=$(gtk4_conf_prepend)
    others=$(gtk4_other_settings)
    [ -n "$others" ] || return 0
    echo "$others" | while IFS= read -r file; do
        echo "# GIO_EXTRA_MODULES is also set in $file: the module's directory goes in front of it"
        first=$(printf '%s\n%s\n' "$GTK4_ENV_NAME" "${file##*/}" | LC_ALL=C sort | head -n 1)
        if [ "$first" = "$GTK4_ENV_NAME" ] && [ "${file##*/}" != "$GTK4_ENV_NAME" ]; then
            echo "note: $file is read after $GTK4_ENV_NAME; unless it keeps the earlier value (\${GIO_EXTRA_MODULES:+:\$GIO_EXTRA_MODULES}), GTK 4 apps will not load the module"
        fi
    done
}

# Refuses, after the build, a build that made no module.
check_gtk4_built() {
    [ "$dry" = 1 ] || [ -f "$build/cargo/release/$GTK4_LIB" ] ||
        die "the build made no $build/cargo/release/$GTK4_LIB; nothing was changed"
}

# The module, then the env file that names its directory. The env file
# is the user's: no sudo. It is written next to itself and moved in, so a
# failed write never leaves half a line for the next login.
install_gtk4() {
    run $sudo install -D -m 0644 "$build/cargo/release/$GTK4_LIB" "$dest$GTK4_SO"
    if [ -f "$dest$GTK4_ENV" ] && ! gtk4_env_ours; then
        echo "replaced: $GTK4_ENV, which differed from what this installer writes"
    fi
    run mkdir -p "$dest${GTK4_ENV%/*}"
    new=$dest$GTK4_ENV.new
    # printf, not echo: dash's echo would turn the \n into a newline.
    printf '%s\n' "+ printf '%s\\n' '$gtk4_conf' >$new"
    if [ "$dry" = 0 ]; then
        printf '%s\n' "$gtk4_conf" >"$new" || {
            rm -f "$new"
            die "writing $new failed; $GTK4_ENV was left as it was"
        }
    fi
    if ! { run chmod 0644 "$new" && run mv "$new" "$dest$GTK4_ENV"; }; then
        rm -f "$new"
        die "moving $new into place failed; $GTK4_ENV was left as it was"
    fi
}

# Whether directory $1 holds nothing but (at most) the entry $2, which
# this run removes first (in a dry run, only prints its removal).
only_holds() {
    case $(ls -A "$1") in
        "" | "$2") return 0 ;;
    esac
    return 1
}

# The env file if it still is ours (one someone changed is kept), the
# module, then its directory and /usr/local/lib/escapefromny if nothing
# else is in them. Used by uninstall and --without-gtk4-menus.
remove_gtk4() {
    if ! present "$dest$GTK4_ENV"; then
        echo "absent: $GTK4_ENV"
    elif gtk4_env_ours; then
        run rm -f "$dest$GTK4_ENV"
    else
        echo "kept: $GTK4_ENV differs from what this installer writes; remove it by hand if it is no longer needed"
    fi
    if present "$dest$GTK4_SO"; then
        run $sudo rm -f "$dest$GTK4_SO"
    else
        echo "absent: $GTK4_SO"
    fi
    entry=$GTK4_LIB
    for dir in "$GTK4_DIR" "${GTK4_DIR%/*}"; do
        [ -d "$dest$dir" ] || return 0
        if ! only_holds "$dest$dir" "$entry"; then
            echo "kept: $dir holds more than EscapeFromNY's GTK 4 menus module"
            return 0
        fi
        run $sudo rmdir "$dest$dir" || die "could not remove $dir"
        entry=${dir##*/}
    done
}

# The closing note: the environment.d file only takes effect when the
# user manager starts, which is when no session of the user is left (with
# linger, at a reboot).
gtk4_done() {
    if [ "${gtk4-0}" = 1 ]; then
        echo "The GTK 4 menus take effect once all your sessions have ended (or after a reboot); with linger, after a reboot: GTK 4 apps started after that load the module ($GTK4_ENV sets GIO_EXTRA_MODULES). To turn it off, see \"The GTK 4 menus option\" in install/README.md."
    elif [ "$gtk4_remove" = 1 ]; then
        echo "The GTK 4 menus module is gone; apps already running keep it until they quit, and the session drops GIO_EXTRA_MODULES once all your sessions have ended (or after a reboot); with linger, after a reboot."
    fi
}
