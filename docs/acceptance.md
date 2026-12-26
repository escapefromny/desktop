# cabbie 0.1.0: acceptance and cutover (M11)

This is the manual acceptance for cabbie 0.1.0 on buildserver (plan
cabbie-0.1, work item M11): install, cut over from Toshy, then check by
hand everything the automated gates cannot reach (keys.md, Test plan,
"Manual acceptance on buildserver"). Brandon runs it at the buildserver
desktop, with a terminal on mymacbook as the fallback.

## Read this first

- **The installer builds on the machine it installs.** `sh
  install/install.sh` builds snake, cabbie and the extension there, and the
  extension needs node, which buildserver does not have
  ([install.md](acceptance/install.md), Prerequisites).
- **Toshy may already be gone.** The plan and the loop's state say Toshy
  was removed from buildserver. The runbook finds its units generically; if
  there are none, record that and skip the Toshy steps.

## Order

1. [cutover.md](acceptance/cutover.md) §1: capture the before-state. Do this
   before installing anything.
2. [install.md](acceptance/install.md): the gates, a dry run, then the
   install (snake, the extension, the data and the Mac keys).
3. [cutover.md](acceptance/cutover.md) §2 onward: stop Toshy, start cabbie,
   verify. §5 is the emergency release; read it before §3. §6 is rollback.
4. The checklists, in any order:
   - [checklist-keys.md](acceptance/checklist-keys.md): keys.md's manual
     acceptance list, app by app.
   - [checklist-extension.md](acceptance/checklist-extension.md): the GNOME
     extension against the real daemon, including the paused state.
   - [checklist-hardware.md](acceptance/checklist-hardware.md): touchpad,
     wheel, IBus, KVM, Keychron, lock LEDs.
5. [troubleshooting.md](acceptance/troubleshooting.md) when something fails.
6. The decisions below, then sign off.

Record a failure with the item's number, what you did, what happened and
the matching `journalctl --user -u cabbie.service` lines.

## Decisions for Brandon to confirm during acceptance

Each was taken by the loop or the coordinator and is reversible. Watch for
the behavior named, then confirm or override.

- [ ] **Lone modifier leak under 0 ms suspend (M3 gap 1).** With the global
      `suspend_ms = 0`, a remap in an app without a suspend override sends
      the input modifier first: Option-Left in Nautilus or GNOME Text Editor
      sends Alt down, Alt up, Ctrl-Left; a remapped physical-Ctrl combo in a
      GUI app sends a lone Super tap first. Observe: any menu-bar flash or
      focus jump in an app that reacts to a lone Alt, and any overview flash
      (there should be none, since overlay-key is `''`). Decide whether the
      "press the new modifiers before releasing the old" change is wanted.
- [ ] **Diagnostics double tap lets the first tap through (M5b gap 4).** The
      first Shift-Option-Cmd-I goes to the app at once as Shift-Alt-Ctrl-I;
      the second within `tap_interval` sends the diagnostics notification.
      Observe in [checklist-keys.md](acceptance/checklist-keys.md) K12.
      Alternative: hold the first tap back until the interval passes.
- [ ] **F15 only logs (M5b gap 5, G12).** F15 writes the dump to the
      journal and shows nothing; the notification comes from the double
      tap. Observe in K12.
- [ ] **Toggle persistence (M5b gaps 2/3).** `toggle_forced_numpad`
      persists to `~/.local/state/cabbie/runtime.toml`; the Caps Lock and
      Num Lock notification toggles last only until cabbie restarts.
- [ ] **Keychron K3 override (S8).** The shipped `settings.toml` types
      `Keychron Keychron K3` as `apple`, which matters only under
      `pc_layout = "position"`. Observe in H6. Alternative: drop the entry
      and record it as a divergence.
- [ ] **Emergency release sticks (R-R1-D-1).** After F16 or the chord,
      lock/unlock and extension disable/enable keep cabbie paused; only a
      new daemon (restart) re-applies the "Mac keys" preference. Observe in
      [checklist-extension.md](acceptance/checklist-extension.md) E13–E17.
- [ ] **Pending tap-and-hold resolves on a click or the wheel only
      (R-R2-A-1, refined by your R-R3-AB-1 ruling).** Pointer motion and
      touch contact only feed the recency window. Observe in H1–H4.
- [ ] **Recency window and tap-and-hold (R-fix-A1).** keys.md does not say
      whether a key pressed within `pointer_recency_ms` of pointer activity
      resolves a tap-and-hold at once; the build does not (only a click or
      the wheel does). Observe in H3.
- [ ] **IBus warning on the first skipped action, not at start
      (R-R2-C-4).** cabbie no longer warns at login if IBus is slow to
      start; it warns once when a `unicode` action is actually skipped.
      Observe in H8.
- [ ] **Deskflow 1.27 wording (M6 gap 1).** `leaving computer` /
      `entering computer` count like `leaving screen` / `entering screen`.
      Observe in H9 if you run Deskflow.
- [ ] **`jiff` dependency (M6 gap 5)** in `cabbie-kvm`, beyond keys.md's
      dependency list. Nothing to observe; confirm or ask for the
      hand-rolled replacement.
- [ ] **Raw keys are not suspended (M2 gap 2).** With
      `capslock_mode = "esc_and_lctrl"`, a held Caps (raw Left Ctrl) goes
      out at once, so a remap under it shows a lone Ctrl first. Observe
      while running H1–H4 with that mode, if you use it.

## Sign-off

- [ ] Every item in the three checklists passes, or has a recorded failure.
- [ ] Every decision above is confirmed or overridden.
- [ ] The reboot item (K14) passes: the journal is quiet.
