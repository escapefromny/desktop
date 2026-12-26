# Install on buildserver

Part of [acceptance.md](../acceptance.md). Capture the before-state first
([cutover.md](cutover.md) §1). Nothing here starts cabbie:
`sh install/install.sh install --with-keys` enables `cabbie.service`, which starts at the next login or
by hand in [cutover.md](cutover.md) §3.

## Prerequisites

- [ ] You are at the buildserver desktop, logged in to GNOME on Wayland,
      with a terminal open there, and a terminal on mymacbook.
- [ ] `ssh -o BatchMode=yes buildserver true` on mymacbook exits 0, and
      `ssh buildserver systemctl --user is-system-running` prints a state.
      This is the fallback if the keyboard stops working
      ([cutover.md](cutover.md) §5).
- [ ] cabbie can read the keyboards: `id -nG` lists `input`, or logind's
      `uaccess` ACL gives the session access (`getfacl /dev/uinput` lists
      your user). If neither: `sudo usermod -aG input $USER`, then log out
      and in (the installer does not do this; `cabbie doctor` reports it).
- [ ] `/home/tester/.cargo/bin/cargo`, `glib-compile-schemas` and node
      exist on the machine you install on: the installer builds snake,
      cabbie and the extension itself, and the extension's TypeScript
      needs `npm ci` run once in `extension/`. buildserver has no node
      today, so it cannot run the installer until it does.
- [ ] The configs checkout sits next to the code checkout (`../configs`),
      or `EFNY_CONFIGS_DIR` names it (an absolute path).
- [ ] You know your sudo password: the installer calls `sudo` itself. Run it
      as yourself, never with sudo (it refuses to run as root without
      `DESTDIR`).

## 1. Get the tree to a build directory

Never build from `/home/tester/work` (Syncthing-shared with mymacbook).
Put the code checkout at the commit you are accepting, and the configs
checkout next to it, in a build directory outside it, and run the gates
there ([README.md](../../README.md), Checks).

- [ ] The gates exit 0.
- [ ] Note the commit: `git rev-parse HEAD`. Record it with the results.

## 2. Dry run

In the code checkout:

```sh
sh install/install.sh install --with-keys --dry-run
```

Read every line. `--dry-run` prints each command and runs none, and
builds nothing. `crates/install-tests/tests/golden/devpc-dry-run.txt` is
what a dry run without a keys option prints on a machine like devpc with
the old installers' layout and the keys installed; with `--with-keys`,
expect, in order:

- `# Mac keys: install (--with-keys)`
- `# build EscapeFromNY 0.2.0 from …`, then the `mkdir`, `mktemp -d`,
  `cargo build --release --locked … -p escapefromny -p cabbie`, the
  extension's `tsc`, copies and `glib-compile-schemas --strict` lines
- `# check the keys data: …/cabbie check <configs>/keys (after the build,
  which a dry run does not do)`
- `# replace /usr/share/escapefromny/<tree> with <configs>/<tree>` for
  menus, accels, borders and keys, each staged as `.<tree>.new`, the old
  one moved to `.<tree>.old`, then swapped
- `sudo install …` lines for snake, its unit, cabbie, its unit, the udev
  rule, `uinput.conf` (or `kept: … already loads uinput; left as it is`:
  buildserver already has a file there that is not cabbie's; if it does
  not load uinput, install refuses before changing anything), the
  hid_apple file (or `unchanged: …`) and the merged quirks file
- `# replace the extension …` and its `mv`/`cp -R` lines
- `systemctl --user daemon-reload`, `enable snake.service`,
  `try-restart snake.service`
- `sudo udevadm control --reload`, the two `udevadm trigger` lines,
  `sudo modprobe uinput`, the fnmode write if hid_apple is loaded, the
  initramfs step, `systemctl --user enable cabbie.service`,
  `systemctl --user try-restart cabbie.service`
- for `org.gnome.mutter overlay-key` and
  `org.gnome.shell.keybindings toggle-overview`, `unchanged: …` or
  `would set: … from <old> to <new>`
- `gnome-extensions enable snake@escapefromny`, then the
  `keyboard-enabled true` write
- `dry run: nothing was changed.`

## 3. Install

```sh
sh install/install.sh install --with-keys
```

It builds first (about a minute on devpc), refuses before changing
anything if the keys data does not pass the new cabbie's `cabbie check`,
and then installs.

- [ ] It ends with `installed EscapeFromNY 0.2.0. …`.
- [ ] `ls /usr/share/escapefromny` lists `accels borders keys menus`, and
      `cabbie check /usr/share/escapefromny/keys` prints `ok`.
- [ ] `cabbie --version` and `snake --version` print `… 0.2.0`.
- [ ] `systemctl --user is-enabled cabbie.service snake.service` prints
      `enabled` twice.
- [ ] `gsettings get org.gnome.mutter overlay-key` prints `''`.
- [ ] `gsettings get org.gnome.shell.keybindings toggle-overview` prints
      `['<Shift><Control>space']`.
- [ ] `grep -A4 '# cabbie begin' /etc/libinput/local-overrides.quirks`
      shows `MatchName=cabbie keyboard` and
      `AttrKeyboardIntegration=internal`.
- [ ] `ls -l /dev/uinput` shows group `input` and mode `crw-rw----` (a
      trailing `+` is the `uaccess` ACL).
- [ ] `ls ~/.local/share/gnome-shell/extensions/snake@escapefromny` shows
      `metadata.json`, `extension.js` and `schemas/`.
- [ ] With an Apple keyboard, or one in Mac mode, plugged in:
      `cat /sys/module/hid_apple/parameters/fnmode` prints `1`, the top row
      sends media keys and Fn with it sends F1-F12; after a reboot it still
      does.

[install/README.md](../../install/README.md) lists everything the
installer changes and why. `sh install/install.sh uninstall` reverses all
of it but the extension's settings; it resets `overlay-key` and
`toggle-overview` only where they still hold the values install set. GNOME on Wayland loads the extension's new code
at the next login; enabling it is in [cutover.md](cutover.md) §3, after
Toshy is stopped.

## 4. Doctor (after cutover)

`cabbie doctor` checks every install item plus the `input` group, XKB
options, Toshy not running, the extension, IBus and Firefox's
`ui.key.menuAccessKeyFocuses`. Run it in [cutover.md](cutover.md) §4, once
cabbie and the extension are running.
