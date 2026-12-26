# Checklist: the GNOME extension against the real daemon

Part of [acceptance.md](../acceptance.md). The extension's unit and D-Bus
tests run against a fake daemon; this is the only end-to-end coverage
(plan M7; `reports/M7.md`, "Manual checks for M11"; `reviews/R2-D-extension.md`,
"What remains manual"). E13–E17 are the only coverage of the extension's
cross-disable persistence (`src/cabbie/index.ts`).

Keep three terminals open on buildserver:

```sh
journalctl --user -f -o cat /usr/bin/gnome-shell | grep escapefromny
dbus-monitor --session "destination='com.escapefromny.cabbie'"
```

and one for one-off calls. Shorthand used below:

```sh
CB="com.escapefromny.cabbie /com/escapefromny/cabbie com.escapefromny.cabbie1"
busctl --user call $CB Status        # "Status()"
```

The preference itself can be read without changing it:

```sh
gsettings --schemadir /home/tester/.local/share/gnome-shell/extensions/snake@escapefromny/schemas \
  get org.gnome.shell.extensions.escapefromny keyboard-enabled
```

## E1–E12: M7's checks

- [ ] **E1 Install and enable.** After the login in
      [cutover.md](cutover.md) §3, the App menu shows a "Mac keys" submenu
      above Quit. Its feature check marks match `Status()`'s `features`.
- [ ] **E2 Focus.** Switch between Ptyxis and Firefox. Each switch sends one
      `SetFocus` (dbus-monitor), and `Status()`'s focus and `context`
      follow: `terminal` for Ptyxis, `gui` for Firefox. A Flatpak app
      reports its Flatpak id; an X11 app (VS Code) reports its desktop id.
- [ ] **E3 Title.** Open a Thunderbird compose window; change tabs in
      Firefox. `SetFocus` carries the new title. A page that is loading
      (a burst of title changes) produces one call, not many.
- [ ] **E4 Overview.**
  - Press the overview (Cmd-Space). `SetFocus("org.gnome.Shell",
    "gnome-shell", "")` is sent and `context` is `gui`.
  - From a focused terminal, open the overview, type a search, Cmd-A: it
    selects all.
  - Close the overview: the terminal's tuple is sent again.
- [ ] **E5 Lock.** Lock the screen. The gnome-shell tuple is sent before or
      as it locks. After unlocking, `SetEnabled` and the real focus are
      sent.
- [ ] **E6 Toggle off and on.**
  - In the extension's preferences (General), turn "Mac keys" off:
    `SetEnabled(false)` is sent, the keyboard types plain Linux keys, and
    focus changes send nothing.
  - Turn it back on: `SetEnabled(true)` and the current focus are sent.
  - Do the same from the submenu's "Enable Mac keys": the preferences
    switch follows.
- [ ] **E7 Daemon restart.**
  - With the toggle off, `systemctl --user restart cabbie.service`: the new
    daemon receives `SetEnabled(false)` at once, and `Status()` shows
    `enabled` false.
  - With it on, restart again: it receives `SetEnabled(true)` and the
    current focus.
- [ ] **E8 Persistence.** Turn the toggle off, log out and in, restart
      cabbie: it stays off (`keyboard-enabled` reads `false`). Turn it on
      again afterwards.
- [ ] **E9 Features.** Toggle a feature in the submenu (Dialog ergo):
      `Status()`'s `features` changes, and reopening the menu shows the new
      check mark. With the menu open, run
      `busctl --user call $CB SetFeature sb dialog_ergo true` (or `false`):
      the menu follows. Leave it on at the end.
- [ ] **E10 Settings.** Pick Caps Lock → the Esc-and-Cmd choice and Option
      key characters → ABC. `Status()`'s `settings` shows
      `capslock_mode` `esc_and_cmd` and `option_chars` `abc`, the dot
      moves, and `~/.local/state/cabbie/runtime.toml` holds both. Set them
      back to your normal values.
- [ ] **E11 Daemon absent.** `systemctl --user stop cabbie.service`: the
      submenu and its separator disappear from the App menu, and the
      gnome-shell log has no `SetFocus failed` lines while you switch
      windows. `systemctl --user start cabbie.service`: the submenu is
      back.
- [ ] **E12 No regressions.** The global menu bar, the App menu's Hide,
      Show All, window actions and Quit, and the rounded corners and
      borders behave as before. Turning Global Menu off and on in
      preferences still works; with it off there is no App menu (so no
      submenu), and focus pushing continues (dbus-monitor).

## E13–E17: the paused state (R-R1-D-1)

Start with "Mac keys" on and cabbie running.

- [ ] **E13 Release.** Press F16, or hold Left Ctrl + Left Alt + Esc for
      2 s. The submenu item reads "Mac keys paused", unchecked; `Status()`
      shows `enabled` false; `keyboard-enabled` still reads `true`.
- [ ] **E14 Lock and unlock.** Lock and unlock the screen: still "Mac keys
      paused", and remapping is still off (Cmd-C in a GUI app does not
      copy). dbus-monitor shows no `SetEnabled(true)` at unlock.
- [ ] **E15 Disable and re-enable the extension while paused.**
      `gnome-extensions disable snake@escapefromny`, then
      `gnome-extensions enable snake@escapefromny`: still paused, no
      `SetEnabled(true)`.
- [ ] **E16 Resume.** Click "Mac keys paused": `SetEnabled(true)` and the
      current focus are sent, remapping resumes, and the item reads
      "Enable Mac keys", checked.
- [ ] **E17 Restart re-applies the preference.** Pause again (E13), then
      `systemctl --user restart cabbie.service`: the new daemon receives
      `SetEnabled(true)` and remapping is on. Pause again, lock the screen,
      restart cabbie from mymacbook
      (`ssh buildserver systemctl --user restart cabbie.service`), unlock:
      `SetEnabled(true)` is sent at unlock and remapping is on.

## E18–E21: notifications and reload, end to end

- [ ] **E18 Caps Lock.** With `capslock_mode` `caps`, press Caps Lock: a
      notification says it is on; again: off. The keyboard's LED matches.
- [ ] **E19 Forced numpad.** On a keyboard with a keypad, Option-NumLock
      (Option-Clear on an Apple keypad) toggles forced numpad with a
      notification each way. Leave it as it was.
- [ ] **E20 Bad config keeps the last good one.**
      `mkdir -p ~/.config/escapefromny/keys/keymaps`, then write
      `~/.config/escapefromny/keys/keymaps/05-mine.toml` containing:

      ```toml
      [[keymap]]
      name = "acceptance"
      [keymap.map]
      "Cmd-Nonsense" = "Ctrl-C"
      ```

      One notification names the file, the line and the reason; the
      journal has the same; Cmd-C still copies. `Status()` carries the
      config error.
- [ ] **E21 Good config applies.** Change the line to
      `"Shift-Cmd-F12" = { notify = "acceptance ok" }` and save: the next
      Shift-Cmd-F12 shows "acceptance ok", and `Status()` has no config
      error. Then delete `05-mine.toml` (and the directories, if you made
      them only for this).
