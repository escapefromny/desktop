# Checklist: keys.md manual acceptance

Part of [acceptance.md](../acceptance.md). keys.md, Test plan, "Manual
acceptance on buildserver", item by item, with cabbie and the extension
running after the cutover. Use the external Apple keyboard unless an item
says otherwise; combos are in Mac terms (Cmd is the Apple Cmd key).

If a result surprises you, focus the app, run `cabbie context` for its
class, and compare with what the config says:

```sh
cabbie test --app <class> --desktop gnome --distro ubuntu <combo>
```

It prints the output and the keymap that decided it.

## K1. Firefox

- [ ] Cmd-T opens a tab, Cmd-W closes it, Cmd-L focuses the address bar.
- [ ] Cmd-1 selects the first tab (Alt-1), Cmd-9 the last.
- [ ] Option-Cmd-Right / Option-Cmd-Left go to the next / previous tab.
- [ ] Cmd-Comma opens a new tab with `about:preferences` loaded.
- [ ] In the address bar, Cmd-Backspace deletes to the start of the line
      (Shift-Home, Backspace).
- [ ] Shift-Cmd-Minus does nothing.
- [ ] Option-Left / Option-Right in the address bar move by word, and the
      menu bar never flashes (Firefox's 1 s suspend override).
- [ ] Shift-Cmd-N opens a private window (Ctrl-Shift-P).
- [ ] Cmd-Q quits Firefox (Ctrl-Q).

## K2. Chrome

- [ ] Cmd-T, Cmd-W, Cmd-L as in Firefox.
- [ ] Cmd-Comma opens a new tab with `chrome://settings`.
- [ ] Cmd-LeftBrace / Cmd-RightBrace go back / forward.
- [ ] Cmd-Y opens history (Ctrl-H).
- [ ] Option-Cmd-I opens developer tools.
- [ ] Cmd-Q closes the window (Alt-F4).

## K3. Ptyxis

- [ ] Select text, Cmd-C, then Cmd-V: the text is pasted (Ctrl-Insert,
      Ctrl-Shift-V).
- [ ] Run `sleep 100`. With nothing selected, press Cmd-C: `sleep` keeps
      running. Stray escape-sequence noise at the prompt is the accepted
      cost (keys.md, Errors and edge cases).
- [ ] Physical Ctrl-C then interrupts `sleep` (Ctrl stays Ctrl in
      terminals).
- [ ] Cmd-T opens a tab (Ctrl-Shift-T), Cmd-W closes it (Ctrl-Shift-W).
- [ ] At the prompt, Option-B / Option-F move back / forward by word
      (Option is Meta in terminals; Option characters are off there).
- [ ] Physical Ctrl-R starts reverse search; Ctrl-A / Ctrl-E go to the
      start / end of the line.

## K4. VS Code

- [ ] In the editor, select text, Cmd-C, Cmd-V: copy and paste work.
- [ ] In the embedded terminal, Cmd-C on a selection copies (Ctrl-Insert),
      and physical Ctrl-C interrupts a running `sleep 100`.
- [ ] Option-Left / Option-Right move by word and never focus the menu bar
      (Alt-F19 prefix).
- [ ] Cmd-Backspace deletes to the start of the line.
- [ ] Cmd-G finds the next match (F3); Option-Cmd-F opens replace.

## K5. Nautilus (Enter-to-rename)

- [ ] Select a file and press Enter: rename starts (F2). Type a name and
      press Enter: the rename is accepted.
- [ ] Press Enter again on a selected file: rename starts again.
- [ ] Cmd-Down opens the selected folder or file.
- [ ] Cmd-L, type a path, Enter: Nautilus goes there (Enter is Enter in
      the location field).
- [ ] Cmd-F, type, Enter: the search runs, no rename starts.
- [ ] Switch to another app and back, select a file, Enter: rename starts
      (the state resets when the app changes).
- [ ] Cmd-Backspace moves the selection to the trash.
- [ ] Cmd-Up goes to the parent folder; Cmd-LeftBrace goes back.

## K6. XDG Save dialog

In Firefox, Cmd-S on a page opens the GNOME Save dialog.

- [ ] With the dialog focused, double-tap Shift-Option-Cmd-I: the
      diagnostics notification shows the dialog's class and a `Save As`
      title, and the open/save dialog keymap among the active keymaps.
- [ ] Cmd-Up goes to the parent folder (Alt-Up); Cmd-Left / Cmd-Right go
      back / forward.
- [ ] Cmd-Down on a selected folder opens it (Enter).
- [ ] Typing a file name and pressing Enter saves (no rename latch here).
- [ ] Esc closes the dialog.

## K7. Cmd-Tab

- [ ] Hold Cmd, press Tab repeatedly: the switcher stays open and steps
      through the apps. Release Cmd: the highlighted app is focused.
- [ ] Shift-Cmd-Tab with Cmd held steps backwards.
- [ ] Cmd-` with two windows of one app open switches between them, held
      the same way.
- [ ] Option-Tab does nothing (it never opens the switcher).

## K8. PC keyboard by label

Use any PC keyboard (buildserver has no built-in one) with no
`devices.override` entry.

- [ ] The journal's `grabbed <name> … as apple (PC keyboard, by pc_layout)`
      line, or `cabbie devices`, shows it typed `apple`.
- [ ] Win-Tab switches apps, as Cmd-Tab does on the Apple keyboard.
- [ ] Win-C / Win-V copy and paste in GNOME Text Editor and Firefox.
- [ ] Alt-Left / Alt-Right move by word.
- [ ] Hold Win on the PC keyboard and press C on the Apple keyboard: it
      copies (roles merge across keyboards).

## K9. Cmd-Space and a lone Ctrl tap

- [ ] Cmd-Space opens the overview (Shift-Ctrl-Space, the launcher).
- [ ] A lone tap of physical Ctrl does not open the overview.
- [ ] A lone tap of Cmd does nothing visible (a lone Ctrl, unless GNOME's
      Locate Pointer is on, which shows its ring).
- [ ] With the EscapeFromNY extension enabled: Cmd-H hides the focused
      app (Ctrl-Alt-Super-H, the extension's hide-app), Option-Cmd-H hides
      every other app (Ctrl-Alt-Shift-Super-H, hide-others) and Cmd-Q in
      GNOME Text Editor quits it (Ctrl-Alt-Super-Q, quit-app). Without the
      extension those three do nothing.
- [ ] Cmd-M minimizes the focused window (Super-H).
- [ ] Shift-Cmd-4 opens GNOME's screenshot UI in area selection (Print);
      Shift-Cmd-3 screenshots the whole screen (Shift-Print).

## K10. Cmd-click a link

- [ ] In Firefox, move the mouse onto a link and Cmd-click it: it opens in
      a new background tab (Ctrl-click).
- [ ] Leave the mouse still for 2 s over a link, then Cmd-click without
      moving it. Record the result: this motionless case is the design's
      known floor (keys.md, Pointer awareness), so a plain click is
      acceptable, but note it.

## K11. Overview search

- [ ] Focus a Ptyxis window. Open the overview with Cmd-Space, type
      `settings`, then Cmd-A: the search text is selected (the terminal
      keymap is not active in the overview).
- [ ] Esc closes the overview; Cmd-C in the terminal again copies as in K3.

## K12. Diagnostics

- [ ] In GNOME Text Editor, tap Shift-Option-Cmd-I once: nothing visible,
      no notification (it passed through at once as Shift-Alt-Ctrl-I).
- [ ] Tap it twice quickly: a notification shows the window class, title,
      device, keyboard type, context, matched groups and active keymaps.
- [ ] `cabbie context` in a terminal prints the same fields for the
      terminal.
- [ ] Press F15: `journalctl --user -u cabbie.service -n 5` gets a
      `diagnostics: enabled …` line, and nothing is shown or typed.

## K13. Lock the screen

- [ ] In a GUI app, press Ctrl-Cmd-Q (Super-L): the screen locks.
- [ ] Type the password and Enter: it unlocks (keys are not remapped into
      the password field in a way that breaks it).
- [ ] After unlocking, `cabbie context` names the focused app again, and
      Cmd-C / Cmd-V work in it.
- [ ] In a GUI app, then in a terminal, press Shift-Cmd-Q
      (Ctrl-Alt-Delete, GNOME's `logout` binding): the log-out dialog
      opens. Cancel it.

## K14. Reboot

- [ ] `sudo reboot`, then log in.
- [ ] `systemctl --user is-active cabbie.service` is `active` and
      `systemctl --user show cabbie.service -p NRestarts` is `NRestarts=0`.
- [ ] `journalctl --user -u cabbie.service -b -p warning` prints no
      entries.
- [ ] `journalctl --user -u cabbie.service -b` has only the startup lines
      (grabs, watches, IBus, KVM) and no repeats or error loops.
- [ ] `journalctl -b -p warning | grep -i -E 'cabbie|uinput'` prints
      nothing (see also H5).

## K15. Typing into real apps

- [ ] In GNOME Text Editor, type a paragraph at speed: no dropped, doubled
      or reordered keys, and no stuck modifier afterwards.
- [ ] In GNOME Text Editor, hold physical Ctrl-F (emacs-style, Right):
      the cursor keeps moving right while held and stops on release.
- [ ] Option-G types `©`; Option-2 types `™`; Option-E then E types `é`
      (IBus must be running; see H8).
