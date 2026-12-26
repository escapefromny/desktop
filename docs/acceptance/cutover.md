# Cutover runbook: Toshy to cabbie

Part of [acceptance.md](../acceptance.md). keys.md, Permissions and install,
"Cutover from Toshy": stop and disable both Toshy units, remove Toshy's udev
rule and libinput quirk, install cabbie's. Read §5 (emergency release)
before §3.

All commands run on buildserver unless marked mymacbook. `B` is the
before-state directory:

```sh
B=/home/tester/cabbie-cutover/before
mkdir -p "$B"
```

Set `B` again in every new terminal (§3 logs you out).

## 1. Capture the before-state (before installing anything)

```sh
systemctl --user list-units --all | grep -i toshy        > "$B/toshy-user-units.txt"
systemctl --user list-unit-files | grep -i toshy         > "$B/toshy-user-unit-files.txt"
systemctl list-units --all | grep -i toshy               > "$B/toshy-system-units.txt"
pgrep -af -i toshy                                       > "$B/toshy-processes.txt"
grep -ril toshy /etc/udev/rules.d /etc/libinput /etc/modules-load.d 2>/dev/null > "$B/toshy-files.txt"
ls -l /etc/udev/rules.d /etc/modules-load.d /etc/libinput > "$B/etc-listing.txt" 2>&1
gsettings get org.gnome.mutter overlay-key               > "$B/gsettings.txt"
gsettings get org.gnome.shell.keybindings toggle-overview >> "$B/gsettings.txt"
gsettings get org.gnome.desktop.input-sources xkb-options >> "$B/gsettings.txt"
gnome-extensions list --enabled                          > "$B/extensions-enabled.txt"
cat /proc/bus/input/devices                              > "$B/input-devices.txt"
```

Back up every file install will overwrite or that §2 will move:

```sh
cp -p /etc/udev/rules.d/70-cabbie-input.rules "$B/" 2>/dev/null
cp -p /etc/modules-load.d/uinput.conf "$B/" 2>/dev/null
cp -p /etc/libinput/local-overrides.quirks "$B/" 2>/dev/null
cp -pR /usr/share/escapefromny/keys "$B/shipped-keys" 2>/dev/null
```

- [ ] `$B` holds the files (`shipped-keys` only if a shipped tree was
      already installed; install replaces it whole). buildserver already has a
      `70-cabbie-input.rules` that differs from the shipped one and a
      `uinput.conf` that is not cabbie's; both copies matter for rollback.
- [ ] Note whether `toshy-user-units.txt` is empty. If it is (Toshy already
      removed), skip §2 steps 1–3 and the Toshy parts of §6.

Then do [install.md](install.md) steps 1–3.

## 2. Stop Toshy

1. For each unit in `toshy-user-units.txt` and `toshy-user-unit-files.txt`:
   `systemctl --user disable --now <unit>`. For any in
   `toshy-system-units.txt`: `sudo systemctl disable --now <unit>`.
2. `pgrep -af -i toshy` prints nothing. If a tray or helper is left,
   quit it from its own menu or `kill <pid>`.
3. Disable Toshy's udev rule and libinput quirk, keeping them for rollback.
   For each file in `toshy-files.txt`:
   - a udev rule under `/etc/udev/rules.d/`:
     `sudo mv <file> <file>.toshy-disabled` (udev reads only `*.rules`).
   - a section in `/etc/libinput/local-overrides.quirks` outside cabbie's
     `# cabbie begin` / `# cabbie end` lines: delete that section by hand
     (`sudo -e /etc/libinput/local-overrides.quirks`); the original is in
     `$B`. Never edit between cabbie's markers.
   - anything else: leave it and note it.
   Then `sudo udevadm control --reload` and
   `sudo udevadm trigger --subsystem-match=input`.
4. `systemctl --user list-units --all | grep -i toshy` shows nothing active.

## 3. Start cabbie

1. Log out and back in. `cabbie.service` is enabled, so it starts with the
   session (`WantedBy=graphical-session.target`).
2. `gnome-extensions enable snake@escapefromny`.
3. If cabbie did not start: `systemctl --user start cabbie.service`.

## 4. Verify

- [ ] `systemctl --user is-active cabbie.service` prints `active`.
- [ ] `systemctl --user show cabbie.service -p NRestarts` prints
      `NRestarts=0`.
- [ ] `journalctl --user -u cabbie.service -b` has one
      `grabbed <name> (eventN) as <type> (<step>)` line per keyboard,
      `watching <name> (eventN)` lines for pointers, and no warnings.
      `IBus is running` appears if IBus runs; `KVM watcher started` appears
      with `screen_focus.watch = true` (the default).
- [ ] `gnome-extensions info snake@escapefromny` shows `Enabled: Yes` and
      `State: ACTIVE`.
- [ ] `cabbie doctor` exits 0. It asks you to type a test character for the
      IBus check; every line is PASS (WARN is acceptable only with a reason
      you accept, for example the Firefox `ui.key.menuAccessKeyFocuses`
      advice). Record any WARN.
- [ ] `cabbie devices` lists each physical keyboard as a keyboard, each
      mouse/touchpad as a pointer, and `cabbie keyboard` and
      `cabbie pointer` as virtual.
- [ ] Focus a terminal and run `cabbie context`: it names the terminal's
      app and context `terminal`.
- [ ] Type a sentence and Cmd-C / Cmd-V it in GNOME Text Editor. Keys
      arrive once each, in order, with no stuck modifier.

If any item fails, see [troubleshooting.md](troubleshooting.md). If the
keyboard misbehaves badly, use §5.

## 5. Emergency release

In order of preference:

1. **The chord.** On the keyboard in use, hold Left Ctrl + Left Alt +
   Escape (the physical keys) for 2 s. config cannot remap it.
2. **F16**, on keyboards that have it (an Apple extended keyboard).

   Either one releases every grab and held key and turns remapping off: the
   journal shows `emergency release: disabling`, the keyboard types plain
   Linux keys, and the extension's submenu reads "Mac keys paused". To
   resume, click "Mac keys paused", or
   `busctl --user call com.escapefromny.cabbie /com/escapefromny/cabbie com.escapefromny.cabbie1 SetEnabled b true`,
   or `systemctl --user restart cabbie.service`.
3. **From mymacbook**, if no key works:
   `ssh buildserver systemctl --user stop cabbie.service`. Grabs end when
   the process exits, and `Restart=on-failure` does not restart a clean
   stop. If it keeps coming back:
   `ssh buildserver systemctl --user disable --now cabbie.service`.
4. **Unplug the keyboard**: cabbie releases every key held on its behalf.

- [ ] Before cutting over for good, try 1 (and 2 if you have F16) once,
      then resume. Record that each worked.

## 6. Rollback

1. `systemctl --user disable --now cabbie.service`
2. `gnome-extensions disable snake@escapefromny`, and if you want it gone:
   `rm -r /home/tester/.local/share/gnome-shell/extensions/snake@escapefromny`.
3. In the code checkout ([install.md](install.md)):
   `sh install/install.sh install --without-keys --dry-run`, read it, then
   `sh install/install.sh install --without-keys`. It stops cabbie and
   removes the Mac keys: cabbie's binary and unit, the shipped tree
   `/usr/share/escapefromny/keys`, and cabbie's block from the quirks file
   (the file too, if nothing else is left); the udev rule, `uinput.conf`
   and `/etc/modprobe.d/cabbie-hid-apple.conf` only if they are still
   byte for byte cabbie's (for the last, it also puts hid_apple's fnmode
   back to 3 and rebuilds the initramfs if it holds hid_apple). It keeps,
   as `kept: …`, a rule or hid_apple file someone changed and a
   `uinput.conf` that is not cabbie's. It resets `overlay-key` and
   `toggle-overview` to GNOME's defaults where they still hold the values
   install set (`reset: …`), leaves one you changed since
   (`unchanged: …`), and leaves the extension's settings as they are; step
   6 sets back what `$B` saved. A later plain `install` leaves the Mac keys out. As any install,
   it also installs snake, the extension (and enables it) and the menus,
   accels and borders trees from the checkout; if you did step 2, do it
   again after this. `sh install/install.sh uninstall` (`--dry-run`
   first) is the full removal instead: snake, the extension, every data
   tree and the Mac keys.
4. Restore what §1 saved and §2 moved, if you want it back:
   - `sudo cp -p "$B/70-cabbie-input.rules" /etc/udev/rules.d/` (the
     pre-existing rule, which step 3 removes once install replaced it);
   - each `<file>.toshy-disabled`: `sudo mv <file>.toshy-disabled <file>`;
   - `/etc/libinput/local-overrides.quirks` from `$B`, if you edited it;
   - `$B/shipped-keys`, if §1 saved one:
     `sudo cp -R "$B/shipped-keys" /usr/share/escapefromny/keys` (after
     `sudo mkdir -p /usr/share/escapefromny`);
   - then `sudo udevadm control --reload` and
     `sudo udevadm trigger --subsystem-match=input`.
5. Re-enable Toshy: for each unit recorded in §1,
   `systemctl --user enable --now <unit>` (`sudo systemctl enable --now`
   for system units). If Toshy was already removed, reinstalling it is
   outside this runbook.
6. Compare `gsettings get …` for the three keys in `$B/gsettings.txt`; set
   back any that differ with `gsettings set <schema> <key> "<value>"`.
7. Optional: remove `~/.local/state/cabbie/runtime.toml` and
   `~/.config/escapefromny/keys/` if you created one.
8. Log out and in. Confirm the old setup works and
   `systemctl --user status cabbie.service` reports the unit not found.
