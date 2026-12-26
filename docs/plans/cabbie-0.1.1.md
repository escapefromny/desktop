# Plan: cabbie 0.1.1 (real-disconnect fixes)

Status: approved
Owner: Brandon Sneed
Specs: [keys.md](../specs/keys.md) §Devices, §Lifecycle, §Test plan
Base: cabbie `master` @ bc05498 (0.1.0), extension `master` @ 5354a5d

## Objective

Fix the two bugs found while dogfooding 0.1.0 on labpc (the ProArt P16) on
2026-11-28. Both are failures to meet behavior keys.md already specifies, so
the spec itself doesn't change. The one exception is the unit hardening in
B3, which gets a one-line spec amendment.

## The bugs

### B1: a real USB disconnect goes unnoticed

**Spec it breaks.** keys.md §Devices and §Errors and edge cases: when a
device is unplugged, cabbie releases every output key held on its behalf.
Hotplug must grab a device that comes back.

**What happened.** The Keychron K3 was grabbed on `event5`/`event6`. It
dropped off USB when its connection switch went from Cable to Off. Its
`/dev/input` nodes disappeared, and so did its USB device (5-1.3), but
cabbie:

- logged no removal,
- kept both evdev fds (they show as `(deleted)` in `/proc/<pid>/fd`),
- kept listing the K3 as grabbed in `Status` and `cabbie context`.

When the cable was replugged, the K3 came back on the same `event5`/`event6`
nodes with the same synthetic ID. cabbie didn't grab it, and the K3 sent raw
keys to the desktop until cabbie was restarted.

**Contrast.** Removal of virtual devices (RustDesk's uinput keyboard, a fake
mouse) is logged correctly. Those devices aren't grabbed. The K3's Mac/Win
mode switch doesn't re-enumerate the device and isn't involved.

### B2: shutdown hangs after B1

**Spec it breaks.** keys.md §Lifecycle: on SIGTERM, cabbie releases all
emitted keys and exits.

**What happened.** With B1's dead fds still held,
`systemctl --user restart cabbie` sat in `deactivating (stop-sigterm)` for
more than 35 s before the coordinator sent SIGKILL. While a shutdown hangs, grabbed
keyboards may not type.

**Evidence.** `labpc:/home/tester/cabbie-cutover/bug-hang/`:
- `threads.txt` is the per-thread `comm`, `wchan` and state at the hang. The
  main thread, `cabbie-dev-6` and `cabbie-dev-7` (likely the two dead K3
  readers) are in `futex_do_wait`. The live device threads are in
  `poll_schedule_timeout`.
- `fds.txt` is the fd list at the hang.

### B3: hardening

Defense in depth, so a future hang can't hold the keyboards for 90 s:
- Add `TimeoutStopSec=5` to `install/cabbie.service`.
- Amend keys.md §Permissions and install to list it.

## Work items

- **W1: root cause.** A short write-up in
  `docs/loops/<run-id>/reports/root-cause.md`, covering why a grabbed
  device's ENODEV/POLLHUP isn't turned into a removal, why the re-add is
  skipped, and what the main thread and dead readers wait on at shutdown.
  Confirm it against the evidence above, not just the code.
- **W2: fix B1 and B2.**
  - A reader that sees ENODEV, POLLERR or POLLHUP on a grabbed device ends
    cleanly and reports the removal.
  - The removal releases every output key held for that device and drops
    the device from state and `Status`.
  - A device that reappears, with the same ID or a new one, is grabbed through
    the normal deferred-grab path.
  - Shutdown never waits on a reader that is already gone.
- **W3: tests.**
  - First establish why the existing device tests (which unplug uinput
    devices) didn't catch this, and record it.
  - Add a device integration test (`CABBIE_DEVICE_TESTS=1`, `cabbie-test*`
    devices only) that removes a *grabbed* test device the way a real
    disconnect does, while a key is held. It asserts three things: the key's
    release is emitted, the removal is logged and leaves `Status`, and a
    re-created device with the same name and ID is grabbed again.
  - Add a test that SIGTERM exits within 2 s after such a removal.
  - If uinput can't reproduce the kernel's USB-disconnect behavior on a
    grabbed fd, also cover the reader's error handling with trait-fake unit
    tests, and say so in the root-cause report.
- **W4: B3.** The unit change, the spec amendment on the escapefromny branch,
  and an updated install-asset test if one exists.
- **W5: version.** Bump the workspace to 0.1.1, since these are compatible
  fixes. Check that `cabbie --version` prints `cabbie 0.1.1`.

## Ground rules

- **Branches.** `tester/cabbie-0.1.1` in cabbie, plus escapefromny for W4's
  spec line. Never merge into `master`, push, or add remotes.
- **Code rules.** The same as plan cabbie-0.1:
  - no Tokio, `std::thread` and channels,
  - files under about 300 lines,
  - production quality with exhaustive tests,
  - fmt, `clippy -D warnings` and the tests green at every commit,
  - commit messages that describe the change only, with no AI attribution.
- **Hosts.** Build and test only on buildserver through `just check`. Run
  `just device-tests` there too; it has the `cabbie-test*` ignore rule. Never
  open, grab or write to any input device other than `cabbie-test*`. **Don't
  touch labpc**: it's Brandon's laptop and runs 0.1.0. the coordinator installs the
  fixed build there after the loop reports.
- **Clean room.** None of this touches the shipped defaults or the inventory,
  so no Toshy reading is needed or allowed. If a change does touch
  `defaults/`, run the clean-room scan first.
- **Review.** Light, per Brandon.
  1. Get W1–W5 working.
  2. One full `code-reviewer` pass over the whole diff, against keys.md and
     this plan.
  3. Fix rounds, each re-reviewing only the fixes.
  4. Stop when a round finds no new correctness or safety issue.

  A finding outside this plan's scope becomes a todo, not a fix. Ask Brandon
  only about decisions this plan can't settle.

## Done means

- W1–W5 are delivered on `tester/cabbie-0.1.1`.
- `just check` and `just device-tests` are green on buildserver.
- The review has converged.
- A final report lists the root cause, the commits, the tests added, the
  review findings and how each was resolved, any todos, and the exact
  commit for the coordinator to install on labpc.
