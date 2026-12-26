# Where to look when something fails

Part of [acceptance.md](../acceptance.md). If the keyboard is unusable,
start with [cutover.md](cutover.md) §5.

## Tools

| What | Command |
|---|---|
| cabbie's log, this boot | `journalctl --user -u cabbie.service -b` |
| follow it | `journalctl --user -u cabbie.service -f` |
| warnings only | `journalctl --user -u cabbie.service -b -p warning` |
| unit state and restarts | `systemctl --user status cabbie.service`; `systemctl --user show cabbie.service -p NRestarts` |
| the extension's log | `journalctl --user -f -o cat /usr/bin/gnome-shell \| grep escapefromny` |
| D-Bus calls to cabbie | `dbus-monitor --session "destination='com.escapefromny.cabbie'"` |
| the daemon's state | `busctl --user call com.escapefromny.cabbie /com/escapefromny/cabbie com.escapefromny.cabbie1 Status` |
| the live context | `cabbie context` (needs the daemon) |
| the installation | `cabbie doctor` (`--non-interactive` skips the IBus typing test) |
| devices and why | `cabbie devices` (reads sysfs only; never opens a device) |
| the config tree | `cabbie check` (the whole merged tree), `cabbie check <file or dir>` |
| what a combo does | `cabbie test --app <class> [--title <t>] [--kbtype <k>] [--desktop gnome --distro ubuntu] <combo>…` (see `docs/cabbie-test.md`) |
| diagnostics | double-tap Shift-Option-Cmd-I (notification); F15 (journal) |
| the extension | `gnome-extensions info snake@escapefromny` |

More logging: stop the unit, then run the daemon in a terminal with
`RUST_LOG=cabbie=debug /usr/local/bin/cabbie serve`; Ctrl-C stops it (in a
terminal physical Ctrl stays Ctrl). `RUST_LOG=cabbie=trace` also logs every
key, and says so at startup; use it only for a short reproduction and
delete the output afterwards. Start the unit again when done.

## Symptoms

- **`cabbie serve` exits at start, naming a device node or the input
  group.** Permissions: `id -nG` must list `input`; `ls -l /dev/uinput
  /dev/input/event*` must show group `input`, mode `rw-rw----`. Re-run
  `sh install/install.sh install --with-keys` (it reloads and triggers
  udev), or log out and in after
  `usermod`. A message about the uinput module: `sudo modprobe uinput`,
  and check `/etc/modules-load.d/uinput.conf`.
- **Role defaults work (Cmd-C copies) but no app keymap does (Cmd-Comma in
  Firefox does nothing special).** The shipped tree is missing:
  `ls /usr/share/escapefromny/keys`, and `cabbie doctor` reports it
  (`shipped keymaps`). `sh install/install.sh install --with-keys` installs it
  ([install/README.md](../../install/README.md)). Then `cabbie check`.
- **A keyboard is not remapped.** `cabbie devices` gives its class and
  the reason. A journal line `<name> (eventN) is grabbed by another program;
  not retrying until it is replugged` means something else holds it:
  `pgrep -af -i toshy`, stop it, replug the keyboard. A virtual keyboard
  (`BUS_VIRTUAL` or under `/devices/virtual/input/`) is left alone unless a
  `devices.include` rule names it.
- **App-specific keymaps never apply, `cabbie context` shows an empty
  app.** No focus source: `gnome-extensions info snake@escapefromny` must
  show `Enabled: Yes`, `State: ACTIVE`. Check the extension's log for
  errors. "Mac keys" off also stops focus pushing.
- **Cmd-Space does nothing / a lone Ctrl opens the overview.** The GNOME
  settings: `gsettings get org.gnome.shell.keybindings toggle-overview`
  must be `['<Shift><Control>space']` and
  `gsettings get org.gnome.mutter overlay-key` must be `''`.
  `sh install/install.sh install --dry-run --with-keys` in the checkout
  shows what it would change (`would set:`); without `--dry-run` it sets
  them.
- **Cmd-C and friends misbehave everywhere.** An XKB option that
  reassigns modifiers: `gsettings get org.gnome.desktop.input-sources
  xkb-options`. `cabbie doctor` names it.
- **Touchpad palm rejection stopped working while typing.** The quirk:
  `grep -A4 '# cabbie begin' /etc/libinput/local-overrides.quirks` must show
  `MatchName=cabbie keyboard` and `AttrKeyboardIntegration=internal`; log
  out and in after changing it. `cabbie doctor` checks it.
- **A modifier seems stuck.** Tap it. If that does not clear it, use the
  emergency release ([cutover.md](cutover.md) §5), then resume, and record
  the steps that led to it with the journal around that time.
- **Option characters type nothing, or show hex digits.** Nothing typed:
  IBus is not running (see H8 in
  [checklist-hardware.md](checklist-hardware.md)); `cabbie doctor` checks
  it. Hex digits: the app ignores IBus's Unicode entry, a known limitation
  (keys.md, Errors and edge cases).
- **A config change did nothing, and a notification named a file.** The
  change was invalid and the last good config is still in use. `cabbie
  check` gives the file, line and reason.
- **The unit restarted a few times, then stopped as failed.** The journal
  repeats the same start error, then systemd's `start request repeated too
  quickly`, and `systemctl --user status cabbie.service` shows
  `start-limit-hit`: `Restart=on-failure` retries a permanent failure too,
  every second, until systemd's default start limit stops the unit. Fix the
  cause, then clear the failed state and the start counter with
  `systemctl --user reset-failed cabbie.service` and start it again
  (`systemctl --user start cabbie.service`).
- **A reinstall did not take effect.** The installer restarts a running
  cabbie (`try-restart`); one that was stopped stays stopped until the
  next login, and a staged (DESTDIR) install restarts nothing. An install
  that stopped before the restart (an error above it) leaves a running
  cabbie on the old binary: `systemctl --user restart cabbie.service`.
- **The extension's menu is missing.** With cabbie stopped the submenu
  hides by design (E11). With cabbie running, check the extension's log
  and that Global Menu is on in its preferences.
