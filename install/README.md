# Installing EscapeFromNY

`sh install/install.sh install` puts EscapeFromNY on this machine: snake
(the menu daemon), the GNOME Shell extension, the dock program
`efny-dock` and menu bar program `efny-menubar` the extension runs, the
settings app `efny-settings` and its desktop entry, hauk, which GNOME Shell
loads for apps' menus, the data snapshot from
the configs repository and, as options, the Mac keys (cabbie and what it
needs) and the GTK 4 menus (a GIO module). It builds every part itself
from this checkout. `sh install/install.sh uninstall` removes whatever of
it is installed. `cabbie doctor` checks the Mac keys afterwards.

## What it installs

| Asset | Installed to | Purpose |
|---|---|---|
| snake, built from this checkout | `/usr/local/bin/snake` | the daemon: owns `com.canonical.AppMenu.Registrar` and `com.escapefromny.snake` on the session bus |
| `snake.service` | `/usr/local/lib/systemd/user/snake.service`, then `systemctl --user enable` and `try-restart` | the daemon, `WantedBy=graphical-session.target`, `Restart=on-failure`, `TimeoutStopSec=5` |
| efny-dock, built from `crates/dock` | `/usr/local/bin/efny-dock` | the dock; the extension's dock host starts it from this path, and only this one, while `dock-enabled` is on (see The desktop programs) |
| efny-menubar, built from `crates/menubar` | `/usr/local/bin/efny-menubar` | the menu bar; the extension runs it from this path, and only this one, in the panel's place while `menubar-enabled` is on (see The desktop programs) |
| hauk, built from `crates/hauk` | `/usr/local/lib/escapefromny/shell/libhauk.so` | loaded into GNOME Shell by the extension while the menu bar is on: Chrome, Electron and Qt apps on Wayland then give their menus to snake (crates/hauk/README.md, which also says how to turn it off) |
| efny-settings, built from `crates/settings` | `/usr/local/bin/efny-settings` | the EscapeFromNY Settings app, launched from the skull menu or its desktop entry (see The desktop programs) |
| `org.escapefromny.Settings.desktop` | `/usr/local/share/applications/org.escapefromny.Settings.desktop` | XDG desktop entry for EscapeFromNY Settings (`Exec=/usr/local/bin/efny-settings`) |
| the extension, built from `extension/` | `~/.local/share/gnome-shell/extensions/snake@escapefromny/`, schemas compiled, then `gnome-extensions enable` | the shell hosts for `efny-dock` and `efny-menubar`, focus bridge for snake, window buttons, launch keys and cabbie; the user's, so no sudo |
| `menus/*.json` of the configs checkout | `/usr/share/escapefromny/menus/` | the shipped curated menus and `names.json` (app names) |
| `accels/*.json` of that checkout | `/usr/share/escapefromny/accels/` | the shipped accelerator tables |
| `borders/*.json` of that checkout | `/usr/share/escapefromny/borders/` | the shipped window border rules |
| **Mac keys only:** | | |
| cabbie, built from this checkout | `/usr/local/bin/cabbie` | `cabbie serve` and the other subcommands |
| `keys/` of the configs checkout (its `*.toml`) | `/usr/share/escapefromny/keys/` | the shipped keymaps, modmaps, groups and settings (keys.md, Keymaps and modmaps) |
| `70-cabbie-input.rules` | `/etc/udev/rules.d/70-cabbie-input.rules` | `SUBSYSTEM=="input"` and `KERNEL=="uinput"` get `GROUP="input", MODE="0660", TAG+="uaccess"` |
| `uinput.conf` | `/etc/modules-load.d/uinput.conf` | loads uinput at boot |
| `hid-apple.conf` | `/etc/modprobe.d/cabbie-hid-apple.conf`, then written to `/sys/module/hid_apple/parameters/fnmode` if hid_apple is loaded | `options hid_apple fnmode=1`: keyboards hid_apple drives send media keys from the top row and F1-F12 with Fn, as on a Mac |
| `cabbie.quirks` | merged into `/etc/libinput/local-overrides.quirks` | marks cabbie's output keyboard `AttrKeyboardIntegration=internal` |
| `cabbie.service` | `/usr/local/lib/systemd/user/cabbie.service`, then `systemctl --user enable` and `try-restart` | the daemon, `WantedBy=graphical-session.target`, `Restart=on-failure`, `TimeoutStopSec=5` |
| two GNOME settings | set, not installed | `org.gnome.mutter overlay-key ''` and `org.gnome.shell.keybindings toggle-overview ['<Shift><Control>space']` |
| the extension's `keyboard-enabled` | set, not installed | "Enable Mac keys" on; see The Mac keys option |
| **GTK 4 menus only:** | | |
| the GIO module, built from `crates/gtk4-menus` | `/usr/local/lib/escapefromny/gio-modules/libefnygtk4menus.so` | gives GTK 4 apps a menubar snake can show; see The GTK 4 menus option |
| `GIO_EXTRA_MODULES` | written to `~/.config/environment.d/60-escapefromny-gtk4-menus.conf` | has GIO load the module, once all your sessions have ended (or after a reboot; with linger, after a reboot); the user's, so no sudo |

## Usage

```sh
# A checkout outside a Syncthing folder, with configs/ cloned next to it
# and `npm ci` run once in extension/.
sh install/install.sh install                    # sudo for the system files; the units, extension and settings are yours
sh install/install.sh install --with-keys        # and the Mac keys
sh install/install.sh install --without-keys     # and remove the Mac keys if installed
sh install/install.sh install --with-gtk4-menus  # and the GTK 4 menus (once all your sessions have ended)
sh install/install.sh install --without-gtk4-menus # and remove the GTK 4 menus if installed
sh install/install.sh install --dry-run          # print every command, run none, build nothing
DESTDIR=/tmp/stage sh install/install.sh install # stage the files there; no sudo, nothing live
sh install/install.sh uninstall                  # stop the units, remove every part; reset the two GNOME settings if unchanged
cabbie doctor                                    # check the Mac keys
```

`just install` and `just uninstall` at the root pass their arguments to
it. The options come in any order, each at most once; `uninstall` takes
only `--dry-run`. Anything else prints the usage and exits 2. Run it as
your own user: it calls sudo for the system files itself, and refuses to
run as root without `DESTDIR`, because the units, the extension and the
settings belong to the user.

The data comes from the configs checkout `EFNY_CONFIGS_DIR` names, which
must be an absolute path (as for every test, `tools/configs_dir.rs`), by
default `configs/` next to this repository. One that is missing, set but
empty, relative, or has no `menus/`, `accels/` or `borders/` is refused before
anything changes; with the Mac keys, so is a `keys/` that is missing,
holds no `.toml` files, or does not pass the new cabbie's `cabbie check`.
`SNAKE_CONFIGS_DIR`, which snake's old installer read, gets a note and is
otherwise ignored.

After installing, the script reloads the user manager, enables
`snake.service` and restarts it if it is running, so an upgraded snake
takes effect at once; one not running starts at the next login. GNOME
Shell loads the extension's new code at the next login. With the Mac keys
it also reloads udev rules, triggers the input and uinput devices, loads
uinput, sets hid_apple's fnmode to 1 if the module is loaded, rebuilds the
initramfs if needed (see below), enables `cabbie.service` and restarts it
if it is running, as it does snake, so an upgraded cabbie and the new keys
tree take effect at once, then applies the GNOME settings. This holds
whenever the Mac keys are installed or kept; `--without-keys` stops and
removes cabbie instead, and uninstall restarts nothing. While cabbie
restarts, the keyboards type plain Linux keys for a moment, and a key held
down through the restart is let go of on the desktop and stays ungrabbed
until it comes up (the root README, on keys down at start). A failed
restart of either daemon stops the install with systemctl's status and
message: the files are in place by then, but the steps after it (the
GNOME settings, enabling the extension, `keyboard-enabled`) have not run,
so run the install again once the unit starts. It does not add you to the
`input` group; `cabbie doctor` reports whether you need it.

## The desktop programs

`efny-dock` (`crates/dock`), `efny-menubar` (`crates/menubar`) and
`efny-settings` (`crates/settings`) are built with snake in the same
`cargo build --release --locked` run (`-p escapefromny -p efny-dock
-p efny-menubar -p efny-settings`), must report `efny-dock 0.2.0`,
`efny-menubar 0.2.0` and `efny-settings 0.2.0` for the workspace's version
like the other binaries, and are installed with every install: like snake,
none has an option of its own. All three are installed `0755`, owned by
root, like snake and cabbie; `efny-settings` also installs its XDG desktop
entry (`org.escapefromny.Settings.desktop`, mode `0644`) to
`/usr/local/share/applications/org.escapefromny.Settings.desktop`.

Any of the three programs may be running while an install happens; that is
the normal upgrade. Each new binary is copied beside the old one as
`/usr/local/bin/.efny-dock.new`, `/usr/local/bin/.efny-menubar.new` or
`/usr/local/bin/.efny-settings.new` and renamed over it, so the installed
path never names a half-written file, a running program goes on with the
inode it started from (the old file is not written into), and the next
start runs the new one. Nothing is restarted: the extension hosts start
the dock and menu bar (and their version checks handle a binary newer than
the running extension), and `efny-settings` is launched on demand from the
skull menu or its desktop entry. A failed copy or rename removes the
staged file and leaves the installed binary as it was; a directory at the
path is refused rather than moved into.

All three go in before every other file (`efny-dock`, then `efny-menubar`,
then `efny-settings` and its desktop entry, before the data, snake, the
keys or the GTK 4 menus, and the extension): they read none of the data,
so a failed copy stops the install before the rest is touched. Uninstall
disables the extension first (its hosts stop the dock and menu bar), then
removes all three binaries, any staged copies an interrupted install left,
and the settings desktop entry; any of them being absent is fine. Dry
runs, `DESTDIR` and the `DESTDIR=/` guard cover all three as every other
file.

## The Mac keys option

| Option | Mac keys installed | Not installed |
|---|---|---|
| `--with-keys` | upgraded; `keyboard-enabled` set to true | installed; `keyboard-enabled` set to true |
| (neither) | upgraded; `keyboard-enabled` set to true only if it has no user value | left out |
| `--without-keys` | removed, as uninstall removes them | left out |

`keyboard-enabled`'s schema default is false (MR-12), so a machine that
had cabbie and never wrote the setting would lose its Mac keys on an
upgrade. With neither option, the script reads the key's own path
(`dconf read /org/gnome/shell/extensions/escapefromny/keyboard-enabled`):
empty means no user value, and the script sets it true; a value the user
chose, true or false, is left as it is. `--with-keys` sets it true
whatever it was. `--without-keys` never writes it. The setting goes
through `gsettings --schemadir` with the installed extension's schemas;
a dry run prints the write, conditional on the read when it would be.
"Installed" means any one of cabbie's binary or unit, its keys tree, its
quirks block, or its udev rule, `uinput.conf` or hid_apple file still byte
for byte cabbie's is there: what uninstall and `--without-keys` would
remove. A rule or hid_apple file someone changed is one they keep, so it
does not count, and a plain install after them leaves the keys out and the
file as it is.

## The GTK 4 menus option

Off by default: only `--with-gtk4-menus` installs it. GTK 4 apps have no
D-Bus menubar for snake to show; the module (`crates/gtk4-menus`) runs
inside each GTK 4 app GIO loads it into and exports the app's own menus
(its menu buttons) as the app's menubar. It is built with `cargo build
--release --locked -p gtk4-menus`, installed alone in
`/usr/local/lib/escapefromny/gio-modules/` (no `giomodule.cache` is
written there, so GIO loads every module in it, which is just this one),
and named by `~/.config/environment.d/60-escapefromny-gtk4-menus.conf`:

```
GIO_EXTRA_MODULES=/usr/local/lib/escapefromny/gio-modules${GIO_EXTRA_MODULES:+:$GIO_EXTRA_MODULES}
```

The line puts the module's directory in front of any value the variable
already has, wherever that value comes from (environment.d(5)): another
environment.d file read before this one, the user manager's own
environment, PAM's `pam_env`. When nothing else sets the variable, the
value is the module's directory alone. Earlier installs wrote that plain
line, `GIO_EXTRA_MODULES=/usr/local/lib/escapefromny/gio-modules`, when
nothing else set the variable; the installer still counts it as its own,
and upgrades and removes it.

Files are read in file-name order whatever their directory, so one that
sorts after `60-` and sets the variable plainly replaces this value. The
script lists the other environment.d files that set it
(`~/.config/environment.d`, `/etc/environment.d`, `/run/environment.d`,
`/usr/local/lib/environment.d`, `/usr/lib/environment.d`, which on Ubuntu
links `/etc/environment` in as `99-environment.conf`) and prints a note
for each one read after this one. The generator reads
`~/.config/environment.d` unless the user manager has its own absolute
`XDG_CONFIG_HOME` (set through PAM or `/etc/environment`), which the
script cannot see; it always writes to `~/.config`.

| Option | GTK 4 menus installed | Not installed |
|---|---|---|
| `--with-gtk4-menus` | upgraded | installed |
| (neither) | upgraded; left as it is if turned off (below) | left out |
| `--without-gtk4-menus` | removed, as uninstall removes them | left out |

It combines with the keys option, each independent of the other.
"Installed" means the module is there, or the env file is still byte for
byte one of the two lines above. Removal deletes the env file only then:
one someone changed is kept, with a `kept:` line, does not count as
installed, and a plain install leaves it as it is; `--with-gtk4-menus`
replaces it, with a `replaced:` line. Removal then deletes the module and
the two directories `/usr/local/lib/escapefromny/gio-modules` and
`/usr/local/lib/escapefromny`, each only if nothing else is in it.

**Turned off.** The module without the env file as written (the file
removed, as the TTY recovery below does, or changed) is the option turned
off by hand. A plain install leaves it off: it writes no env file, leaves
the module as it is (neither built nor upgraded), and says `# GTK 4 menus:
installed, but turned off (no environment file); left as it is, and
--with-gtk4-menus turns it back on` (or `environment file changed, kept as
it is`). `--with-gtk4-menus` turns it back on; `--without-gtk4-menus` and
uninstall remove the module. This differs from the keys' "any part
present means installed, so upgraded" on purpose: an ordinary install, say
to update snake, must not bring back a module the user took out of a
session that broke.

**It takes effect once all your sessions have ended (or after a reboot);
with linger, after a reboot.** environment.d is read by the systemd user
manager when it starts, and every app started in the session inherits
that; nothing is changed in the running manager. The manager starts with
the user's first session and lives until the last one ends (a desktop
login, a text console, an ssh login), or for good with linger
(`loginctl enable-linger`). Removal likewise takes the variable away only
then; apps already running keep the module until they quit.

**Turning it off without uninstalling.** The module does nothing in a
process where either of these holds, checked before anything else:

- `EFNY_GTK4_MENUS=0` in the app's environment (for one app:
  `EFNY_GTK4_MENUS=0 <app>` from a terminal);
- the file `$XDG_CONFIG_HOME/escapefromny/gtk4-menus.disabled` exists
  (`~/.config/escapefromny/gtk4-menus.disabled` by default), for every app
  started after it is created: `touch
  ~/.config/escapefromny/gtk4-menus.disabled`.

**Not covered.** Flatpak apps do not get the session's
`GIO_EXTRA_MODULES` and cannot see the host's module, and snaps set their
own `GIO_MODULE_DIR`; neither gets these menus.

Nor do apps confined by an enforcing AppArmor profile that does not let
them map the module's file. Papers (Document Viewer) on Ubuntu is one:
its profile `/etc/apparmor.d/usr.bin.papers` has no rule for
`/usr/local/lib/escapefromny/`, so opening
`/usr/local/lib/escapefromny/gio-modules/libefnygtk4menus.so` is denied
(the kernel logs `apparmor="DENIED" operation="open"` with that path)
and GIO prints `Failed to load module`. The app runs normally, without
the module; snake shows it from its other sources (the harvest). To see
whether a running app has the module, `grep -c efnygtk4menus
/proc/<pid>/maps` (0: not loaded); to see a denial, `journalctl -k | grep
'apparmor="DENIED"' | grep libefnygtk4menus`. The installer changes no
AppArmor policy; an optional opt-in rule for such apps is an open
decision (see `todo.md`).

**Recovery from a TTY.** If a session misbehaves after installing it
(the desktop will not start, or apps crash at start):

1. Switch to a text console with Ctrl+Alt+F3 and log in.
2. Turn the module off with the kill-switch file. This is the step that
   counts: it works at once, for every app started after it, whatever
   the session's environment says.

   ```sh
   mkdir -p ~/.config/escapefromny
   touch ~/.config/escapefromny/gtk4-menus.disabled
   ```

3. Log out of the desktop and back in (Ctrl+Alt+F1 or F2 back to the
   login screen), or reboot.
4. Optionally, also take the module out of the session's environment:

   ```sh
   rm ~/.config/environment.d/60-escapefromny-gtk4-menus.conf
   ```

   This alone is not enough while any session of yours is open: the
   variable goes only when the user manager next starts, after every
   session has ended, the text console's too (log out of it with `exit`
   before logging in to the desktop again), or after a reboot; with
   linger, only after a reboot. `systemctl --user unset-environment` does
   not help here: it cannot unset a variable that came from
   environment.d (systemctl(1)). A plain install leaves the option off
   once this file is gone (see Turned off above).
5. Later, from a working session, remove the rest with `sh
   install/install.sh install --without-gtk4-menus`, and delete the
   `.disabled` file if you want the module back after a fix.

## Choices

- **Fresh builds (MR-10).** Every install builds snake, efny-dock,
  efny-menubar and efny-settings (and cabbie, with the Mac keys) with
  `cargo build --release --locked`
  into a new directory under `${XDG_CACHE_HOME:-~/.cache}/escapefromny`,
  and the extension with its own `node_modules/.bin/tsc`, then removes
  that directory when it exits, on success, failure or interrupt. A shared `CARGO_TARGET_DIR` can
  link stale crates from another checkout
  (`docs/cabbie-logout-displaychords.md`); a target dir of its own cannot.
  Before installing, each binary must report `snake 0.2.0` /
  `efny-dock 0.2.0` / `efny-menubar 0.2.0` / `efny-settings 0.2.0` /
  `cabbie 0.2.0` for the
  workspace's version, and the extension's `version-name` must match it.
  `SNAKE_BIN` and `CABBIE_BIN`, which the old installers read, are
  refused rather than ignored.
- **Order.** Every check that can refuse runs first, then the build, then
  `efny-dock`, `efny-menubar` and `efny-settings` (see The desktop
  programs),
  then the data (before the other binaries, so a refused or failed copy
  installs nothing else), the files, and last the steps on the running
  system.
- **Data trees.** Each of `menus/`, `accels/`, `borders/` and `keys/` under
  `/usr/share/escapefromny` is replaced as a whole with only the files its
  reader reads (`*.json` directly in the directory; `*.toml` anywhere in
  `keys/`, not dot files, no links, directories 0755 and files 0644), so a
  file dropped from the configs does not linger. The copy is staged next
  to the tree (`.menus.new`), the old tree set aside (`.menus.old`) and the
  new one moved in: a failed copy leaves the installed tree as it was, and
  a failed move puts the old one back. Between the two moves the tree is
  briefly absent. The user trees under `~/.config/escapefromny` are never
  touched.
- **Paths are compiled in.** snake and cabbie read `/usr/share/escapefromny`
  (`SHIPPED_ROOT` in `crates/cabbie-config/src/lib.rs` and snake's
  config readers, which tests hold the script to), not under `/usr/local`
  like the binaries, so the data does not follow an install prefix.
- **Upgrading in place.** The script installs to the paths the three old
  installers used (cabbie's and snake's `install.sh`, the extension's `just
  install`), so it replaces their files where they are.
- **Rule file name.** `70-` sorts before systemd's `73-seat-late.rules`,
  where the `uaccess` tag takes effect; a later name would make
  `TAG+="uaccess"` a no-op. The uinput line also matches
  `SUBSYSTEM=="misc"`, the subsystem uinput's node lives in.
- **Quirk location.** libinput reads `/usr/share/libinput`, which it
  overwrites on update, then `/etc/libinput/local-overrides.quirks`, the
  one file for local quirks, last, so its sections win. That file may hold
  other quirks, so cabbie's section sits between `# cabbie begin` and `#
  cabbie end` lines: installing again replaces the block, and removing it
  deletes the file only if nothing else is left.
- **Units.** `Type=dbus`, so systemd counts each daemon as started once it
  owns its name: `com.escapefromny.cabbie`, and for snake
  `com.escapefromny.snake`, which it claims after
  `com.canonical.AppMenu.Registrar` (`crates/snake/src/bus_names.rs`), so
  owning it means owning both. snake claims names without replacing an
  owner and exits 69 when one is taken, which
  `RestartPreventExitStatus=69` does not retry. `try-restart` restarts
  snake, and cabbie, only if it is running, so installing never starts
  either in a session that had it stopped. snake and the extension ship as a pair: the script
  always installs both.
- **hid_apple's fnmode.** The kernel drives Apple keyboards, and others
  that present themselves as one (a Keychron in Mac mode is 05AC:024F),
  with `hid_apple`, whose default `fnmode=3` (auto) puts F1-F12 first on
  keyboards not made by Apple; a Mac does the opposite, which `fnmode=1`
  gives. The modprobe.d file applies whenever the module loads; the script
  also writes 1 to the live parameter, which needs no replug. Removing the
  keys writes 3, the kernel's default, back, but only when it removed
  cabbie's file.
- **The initramfs.** Ubuntu's initramfs may hold hid_apple, with its own
  copy of modprobe.d taken when it was built. When `lsinitramfs` finds
  `hid-apple.ko` in `/boot/initrd.img-$(uname -r)`, the script runs `sudo
  update-initramfs -u` (on Ubuntu 26.04 dracut's wrapper; `-u` rebuilds
  the newest kernel's image, the one that normally boots next), but only
  when it just wrote or removed cabbie's file, or the image lacks it; an
  unchanged file already in the image needs no rebuild. The image is
  root's alone on Ubuntu, so it is read with sudo; a dry run does not use
  sudo, so it prints the rebuild as conditional. Without `lsinitramfs`,
  `update-initramfs` or the image, it prints a note and carries on.
- **Files cabbie does not own.** `/etc/modules-load.d/uinput.conf` may come
  from another tool. The script leaves such a file alone when it already
  loads uinput, and refuses, before changing anything, when it does not. A
  quirks file with a `# cabbie begin` line and no `# cabbie end` after it,
  or one it cannot read, is refused the same way, by install and uninstall
  alike, since the lines after the marker may be someone else's. The udev
  rule and `cabbie-hid-apple.conf` carry cabbie's name, so install
  replaces them whatever they hold; removal deletes them, and
  `uinput.conf`, only if they are still byte for byte cabbie's.
- **Stopping the units.** Uninstall, and `--without-keys` for cabbie, stop
  and disable each unit before removing anything, and remove nothing when
  the user manager cannot be reached or will not stop it: deleting files
  from under a running daemon would leave it running (cabbie with the
  keyboards grabbed) with a dangling enable link. A unit file deleted by
  hand without `systemctl --user daemon-reload` makes it refuse this way;
  the error says to reload and try again. A unit whose file systemd no
  longer knows (`LoadState=not-found`) may still be running: it is stopped
  by name unless inactive or failed or systemd reports no state (refusing
  if that stop fails), `disable` clears any enable link left (a failure
  there is only a note), and then the files go. `--dry-run` and `DESTDIR`
  only print `systemctl --user disable --now`, without asking the user
  manager anything.
- **The extension.** Install moves the old copy aside and puts it back if
  the new one fails to copy. A failed `gnome-extensions enable` is a note,
  not an error, since every file is in place by then. Uninstall first
  disables it and runs the window buttons' reset
  (`window-buttons/reset.js`, undoing their gtk.css lines, Flatpak
  overrides and button layout); if the reset fails, nothing is removed, so
  it can be run again.
- **Uninstall** removes snake, efny-dock, efny-menubar, efny-settings and
  its desktop entry, the extension,
  the data trees and, if any of it is there, the Mac keys and the GTK 4
  menus, then `/usr/share/escapefromny` if nothing else is in it. When it
  removes the Mac keys, it then resets
  `overlay-key` and `toggle-overview` (`gsettings reset`, so GNOME's Super
  key and overview shortcut come back), each only while it still holds the
  value install set (`''`, `['<Shift><Control>space']`); one the user has
  changed since is left as it is, with an `unchanged: … so it was left as
  it is` line. `install --without-keys` does the same when it removes the
  Mac keys. A dry run reads both and prints `would reset:` or
  `unchanged:`; `DESTDIR` reads and resets nothing (`skip (DESTDIR):`). A
  setting gsettings cannot read or reset is a note, not an error, since
  everything else is done by then. The extension's settings, its
  `keyboard-enabled` included, are left as they are.
- **DESTDIR** loses any trailing slashes and must be absolute. One that is
  nothing but slashes (`DESTDIR=/`) is refused rather than treated as a
  live install; leave it unset (or empty) to act on this machine. With
  `DESTDIR` set, the extension is staged under `$DESTDIR$HOME`.
- **CDPATH.** The script finds its own directory with `CDPATH` cleared, so
  an exported `CDPATH` cannot send it, run by relative path, to another
  checkout.

## Output device names

`cabbie serve` names its uinput devices `cabbie keyboard` and `cabbie
pointer`. The libinput quirk matches `cabbie keyboard` exactly. In test mode
(keys.md, Test plan) the outputs are named `cabbie-test*` instead, which the
quirk does not match.

## Layout and tests

`install.sh` parses the arguments, holds every path, and sources `lib/`:
`common.sh` (dry run, cleanup, the quirks block), `units.sh`, `build.sh`,
`data.sh`, `dock.sh`, `menubar.sh`, `settings.sh`, `extension.sh`,
`gnome.sh`, `hid-apple.sh`, `keys.sh`, `keys-remove.sh`, `gtk4-menus.sh`
and `main.sh` (the two actions, in order). None of it is
installed. The tests are `crates/install-tests`: they run the script under
dash and bash against a copy of `install/` whose paths point into a
scratch directory, with stub commands on `PATH`, so no test touches the
machine.

## Sources

- udev rules syntax and directories: udev(7).
- `uaccess` and `73-seat-late.rules`: systemd-logind and its udev rules
  (`/usr/lib/udev/rules.d/73-seat-late.rules`).
- modules-load.d: modules-load.d(5); modprobe.d and its file order:
  modprobe.d(5).
- hid_apple's parameters: `modinfo hid_apple` and the kernel's
  `drivers/hid/hid-apple.c` (`fnmode`: 0 disabled, 1 fkeyslast, 2
  fkeysfirst, 3 auto).
- The initramfs: lsinitramfs(8), update-initramfs(8).
- libinput quirks: "Device quirks",
  <https://wayland.freedesktop.org/libinput/doc/latest/device-quirks.html>.
- Unit files: systemd.unit(5), systemd.service(5); `try-restart`:
  systemctl(1); user unit search path: `systemd-analyze --user unit-paths`.
- environment.d and its `${VAR:+...}` expansion: environment.d(5),
  systemd-environment-d-generator(8); GIO modules and `giomodule.cache`:
  gio-querymodules(1).
- Extensions: `gnome-extensions(1)`; schemas: `glib-compile-schemas(1)`;
  settings: `gsettings(1)`, `dconf(1)`.
