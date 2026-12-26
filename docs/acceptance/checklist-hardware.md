# Checklist: touchpad, wheel, IBus, KVM and keyboards

Part of [acceptance.md](../acceptance.md). Items the automated gates flag
as "verify in M11", and hardware-specific behavior. `CB` is the shorthand
from [checklist-extension.md](checklist-extension.md):

```sh
CB="com.escapefromny.cabbie /com/escapefromny/cabbie com.escapefromny.cabbie1"
```

## H1–H4: touchpad and a pending Caps (your R-R3-AB-1 ruling)

Only a physical button press or the wheel resolves a pending tap-and-hold
key as its hold. Motion and touch contact (`BTN_TOUCH`, `BTN_TOOL_*`) only
feed the recency window. A tap-to-click is made by libinput from touches,
so cabbie never sees it as a click: with Caps held, it is a Ctrl-click only
once `multipurpose_ms` (1000 ms) has passed and Caps has resolved as its
hold.

Needs a touchpad (an Apple Magic Trackpad or similar). Set Caps to tap
Esc, hold Cmd (Cmd is Ctrl in GUI apps):

```sh
busctl --user call $CB SetSetting sv capslock_mode s esc_and_cmd
```

In Ptyxis, run `cat -v`: an Esc shows as `^[`.

- [ ] **H1 Motion.** Keep a finger moving on the touchpad and tap Caps:
      `^[` appears.
- [ ] **H2 Touch, no motion.** Rest a finger still on the touchpad and tap
      Caps: `^[` appears. Also tap Caps within half a second of moving the
      pointer: `^[` appears (the recency window does not resolve it;
      R-fix-A1).
- [ ] **H3 Physical click and wheel.** In Firefox, hold Caps and press the
      touchpad's physical button (or a mouse button) on a link at once,
      well inside 1 s: it opens in a new tab (Ctrl-click). Release Caps: no
      Esc is sent. Hold Caps and turn a mouse wheel at once: the page zooms
      (Ctrl-scroll).
- [ ] **H4 Tap-to-click.** With tap-to-click on, hold Caps and tap a link
      in under 1 s: a plain click (same tab). Hold Caps, wait more than
      1 s, then tap a link: a Ctrl-click (new tab).

Set `capslock_mode` back to your normal value afterwards (`caps` is the
default). If you use `esc_and_lctrl`, repeat H1–H4 with it: the hold is a
raw Left Ctrl, with the same expectations.

## H5. Hi-res wheel: no libinput warnings

cabbie's `cabbie pointer` declares `REL_WHEEL_HI_RES` and
`REL_HWHEEL_HI_RES`, and carries the pointer half of any combo receiver
(a keyboard and mouse on one USB device) it grabs.

- [ ] After cabbie starts, and again after scrolling with every mouse
      attached for a minute (vertical and, if it has one, horizontal):
      `journalctl --user -b -o cat /usr/bin/gnome-shell | grep -i 'cabbie pointer'`
      and `journalctl -b | grep -i 'cabbie pointer'` show no libinput
      warning or "kernel bug" line.
- [ ] If `cabbie devices` shows a combo receiver, scrolling through it
      moves at the same speed as before the cutover (not doubled, not
      stepped).

## H6. Keychron K3 is apple (S8)

- [ ] Plug in the K3 in its Mac mode. The journal shows
      `grabbed Keychron Keychron K3 (eventN) as apple (devices.override …)`,
      and `cabbie devices` agrees. Cmd-C / Cmd-V copy and paste.
- [ ] `busctl --user call $CB SetSetting sv pc_layout s position`, then
      `cabbie devices`: the K3 is still `apple` (the override), and a PC
      keyboard is now `windows` (PC keyboard, by pc_layout).
- [ ] Switch the K3 to its Windows mode. Record the name `cabbie devices`
      shows for it and its type. If the name is unchanged it stays `apple`.
- [ ] `busctl --user call $CB SetSetting sv pc_layout s label` to restore.
      Switch the K3 back to Mac mode.

## H7. Lock LEDs with an Apple keyboard only

An Apple keyboard has a Caps Lock LED and no Num Lock LED. cabbie takes
each lock's state only from a keyboard with that LED, and leaves a lock no
keyboard reports as unknown.

1. Unplug every keyboard but the Apple one.
2. Turn Caps Lock on (LED on), then
   `systemctl --user restart cabbie.service`.

- [ ] Press Caps Lock: the notification says off, and the LED goes off.
      (cabbie read the state from the LED, not assuming off.)
- [ ] With forced numpad on (the default), press Clear: it acts as Esc,
      and no Num Lock notification appears.
- [ ] Turn forced numpad off (Option-Clear), press Clear: no Num Lock
      notification appears (the state is unknown;
      `journalctl --user -u cabbie.service` has no warning about it).
      Record what the keypad's digits type now.
- [ ] Plug in a PC keyboard with a Num Lock LED: Num Lock presses now
      notify, and the notification matches that keyboard's LED.
- [ ] Turn forced numpad back on (Option-Clear).

## H8. IBus missing: one warning, on the first skipped action (R-R2-C-4)

- [ ] After a reboot (K14), the journal has `IBus is running` (or `IBus
      started`, if IBus came up after cabbie) and no IBus warning.
- [ ] `busctl --user status org.freedesktop.IBus` shows an owner. Run
      `ibus exit`. Within a few seconds the journal shows `IBus stopped`.
      If it shows `IBus started` again at once (GNOME respawned it), this
      item cannot be run this way; record that.
- [ ] In GNOME Text Editor press Option-G: no `©`; it goes out as Alt-G.
      One notification "cabbie: IBus is not running" appears, and the
      journal has one
      `IBus is not running: unicode actions are skipped and Option acts as Alt until it runs`.
- [ ] Press Option-G and Option-2 again: no second notification or line.
- [ ] Start IBus again (`ibus start`, or log out and in): `IBus started`,
      and Option-G types `©`.

## H9. KVM watcher

With Deskflow, Synergy, Input Leap or Barrier running on buildserver as the
**server** (buildserver's keyboard is shared):

- [ ] The journal shows `KVM: following <product> (pid N) in <log path>`.
- [ ] Move the pointer to the other machine: `screen focus off`. Typing
      there arrives unremapped by cabbie (the sharing software reads the
      raw keys; Cmd-C there is whatever that machine does with it).
- [ ] Move back: `screen focus on`, and Cmd-C copies on buildserver again.
- [ ] Hold Shift, cross to the other screen, release Shift there, come
      back: no stuck Shift on buildserver.

As a client instead:

- [ ] The journal shows `KVM: <product> runs as a client; screen focus stays on`,
      and remapping never switches off.

With no sharing software, check the D-Bus path:

- [ ] `busctl --user call $CB SetScreenFocus b false`: Cmd-C in GNOME Text
      Editor no longer copies (keys pass through). `SetScreenFocus b true`:
      it copies again. The journal shows `screen focus off` and
      `screen focus on`.
