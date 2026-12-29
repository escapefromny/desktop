# The two actions, in order: every check that can refuse, the build, then
# the files, then the steps on the running system. Sourced by
# install/install.sh, which sets everything used here; not run on its own
# and not installed.

do_install() {
    configs=$(configs_dir) || exit 1
    if [ -n "${SNAKE_CONFIGS_DIR+set}" ]; then
        echo "note: SNAKE_CONFIGS_DIR is no longer read; the data comes from $configs (EFNY_CONFIGS_DIR names the checkout)"
    fi
    decide_keys
    decide_gtk4
    if [ "$keys" = 1 ]; then
        check_keys
    elif [ "$keys_remove" = 1 ]; then
        quirks_to_tmp
    fi
    [ "$gtk4" = 0 ] || plan_gtk4
    check_build
    build_all
    [ "$keys" = 0 ] || check_keys_with_cabbie
    # The dock, menu bar and settings app go in first: they read none of the
    # data, and a binary newer than the running extension is a case their
    # hosts already handle, so a failed copy leaves everything as it was.
    install_dock
    install_menubar
    install_settings
    install_hauk

    [ "$keys_remove" = 0 ] || remove_keys
    [ "$gtk4_remove" = 0 ] || remove_gtk4
    # The data goes in before the binaries, so a refused or failed copy
    # installs nothing else.
    install_data
    [ "$keys" = 0 ] || install_tree keys copy_toml
    run $sudo install -D -m 0755 "$build/cargo/release/snake" "$dest$SNAKE_EXE"
    run $sudo install -D -m 0644 "$here/snake.service" "$dest$SNAKE_UNIT"
    [ "$keys" = 0 ] || install_keys_files
    [ "$gtk4" = 0 ] || install_gtk4
    install_extension

    live systemctl --user daemon-reload
    live systemctl --user enable snake.service
    # A running snake keeps the old binary until it restarts; one that is
    # not running is left for the next login. cabbie's restart is in
    # keys_live. A failed restart stops the install (set -e).
    live systemctl --user try-restart snake.service
    if [ "$keys" = 1 ]; then
        keys_live
        gnome_settings
    fi
    enable_extension
    # Mac keys on: always with --with-keys; for kept keys only where the
    # user never chose; --without-keys leaves the setting alone.
    if [ "$keys_opt" = with-keys ]; then
        keyboard_enabled
    elif [ "$keys" = 1 ]; then
        keyboard_enabled_if_unset
    fi
    # Also in a dry run, which reads them and says what it would reset.
    [ "$keys_remove" = 0 ] || gnome_settings_reset
    if [ "$dry" = 1 ]; then
        echo "dry run: nothing was changed."
        return
    fi
    echo "installed EscapeFromNY $version. snake.service was restarted if it was running; otherwise it starts at the next login."
    echo "A running efny-dock, efny-menubar or efny-settings goes on with the binary it started from; each runs the new one from its next start."
    echo "GNOME Shell loads the extension's new code, and hauk's, at the next login."
    if [ "$keys" = 1 ]; then
        echo "cabbie.service was restarted if it was running; otherwise it starts at the next login, or now with \`systemctl --user start cabbie.service\`. \`cabbie doctor\` checks the Mac keys."
    fi
    gtk4_done
}

do_uninstall() {
    if keys_present; then
        keys=1
        echo "# Mac keys: installed, so removed too"
        # Refuses a quirks file it cannot rewrite before anything is
        # stopped or removed.
        quirks_to_tmp
    else
        keys=0
        echo "# Mac keys: not installed"
    fi
    gtk4_remove=0
    if gtk4_present; then
        gtk4_remove=1
        echo "# GTK 4 menus: installed, so removed too"
    else
        echo "# GTK 4 menus: not installed"
    fi
    reset_extension
    stop_unit snake.service
    [ "$keys" = 0 ] || stop_unit cabbie.service
    run $sudo rm -f "$dest$SNAKE_UNIT"
    [ "$keys" = 0 ] || run $sudo rm -f "$dest$CABBIE_UNIT"
    live systemctl --user daemon-reload
    run $sudo rm -f "$dest$SNAKE_EXE"
    remove_dock
    remove_menubar
    remove_settings
    remove_hauk
    [ "$keys" = 0 ] || remove_keys_files
    [ "$gtk4_remove" = 0 ] || remove_gtk4
    remove_data
    remove_extension
    [ "$keys" = 0 ] || live sudo udevadm control --reload
    [ "$keys" = 0 ] || gnome_settings_reset
    if [ "$dry" = 1 ]; then
        echo "dry run: nothing was changed."
        return
    fi
    echo "uninstalled. The extension's settings were left as they are."
    gtk4_done
}
