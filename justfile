# cabbie developer recipes. `just --list` shows them.
#
# cabbie is Linux-only and builds only on buildserver. `check` and
# `device-tests` rsync this workspace there and run cargo there, whether
# invoked on the Mac or on buildserver itself; nothing builds locally. See
# scripts/remote.sh. `install` and `uninstall` act on the machine they run
# on: install builds snake, cabbie and the extension fresh from this
# checkout and installs them; see install/README.md.

# rsync to buildserver and run fmt, clippy, tests, the no-tokio guard and the script self-tests there
check:
    sh scripts/remote.sh check

# rsync to buildserver and run every device integration test there, if it has the test-ignore rule
device-tests:
    sh scripts/remote.sh device-tests

# build and install EscapeFromNY on this machine (sudo for the system files); args: [--dry-run] [--with-keys|--without-keys] [--with-gtk4-menus|--without-gtk4-menus]; env: DESTDIR, EFNY_CONFIGS_DIR. See install/README.md
install *args:
    sh install/install.sh install {{args}}

# remove what `just install` added (the two GNOME settings the Mac keys set are reset if unchanged; the extension's are left alone); args: [--dry-run]; env: DESTDIR
uninstall *args:
    sh install/install.sh uninstall {{args}}
