# Plan: cabbie 0.1.0

Status: approved
Owner: Brandon Sneed
Specs: [keys.md](../specs/keys.md), [keys-defaults.md](../specs/keys-defaults.md)

## Objective

Build cabbie 0.1.0 as both specs describe, to the point where it is ready
for the manual acceptance and Toshy cutover on buildserver. The cutover
itself (work item M11) is Brandon's to run.

## Ground rules

These apply to every work item.

- **Repositories.** All of them are local, with no remotes. That means there
  are no PRs, no CI and no review bot. Work item R (the final review) is the
  only code review.
  - `cabbie`: `/Users/tester/work/escapefromny/cabbie`. New; M0 creates it.
  - `extension`: `/Users/tester/work/escapefromny/extension`.
  - `escapefromny` (meta: specs, plans, inventory):
    `/Users/tester/work/escapefromny/escapefromny`.
- **Branches.** Work happens on `tester/cabbie-0.1` in each repo it touches.
  Nothing merges into `master` without Brandon's confirmation.
- **Commits.** One meaningful unit per commit. Messages describe the change
  and nothing else, with no AI attribution, trailers or session links.
- **Code.**
  - Rust, edition 2024, stable toolchain. cabbie is Linux-only: it never
    needs to build or pass on macOS. Cargo on buildserver is
    `/home/tester/.cargo/bin/cargo`.
  - No Tokio, anywhere in the dependency tree. Use `std::thread` and
    channels. zbus is used through `zbus::blocking`, on its default
    async-io executor.
  - Source files stay under about 300 lines.
  - Production quality, with exhaustive tests for every behavior.
  - `cargo fmt`, `clippy -D warnings` and every test must pass at each
    commit.
- **Test hosts.** `buildserver` (Ubuntu 26.04, x86_64) is the only build and
  test host. Agents edit source on mymacbook, but nothing is built or tested
  there, and nothing has to pass there.
  - buildserver is the dogfood and device-test host. Toshy has been removed
    there. It has Rust stable with clippy and rustfmt, `just` and `rsync`,
    and a udev rule that tells libinput to ignore devices named
    `cabbie-test*`.
  - Linux builds and tests run from an rsync'd copy at
    `buildserver:/home/tester/build/escapefromny/`.
    `/home/tester/work` is a Syncthing folder shared with mymacbook, so
    never rsync into it and never build from it.
  - Device integration tests (keys.md, Test plan) create only
    `cabbie-test*` devices, and run only where
    `/etc/udev/rules.d/71-cabbie-test-ignore.rules` exists.
  - Nothing may open, grab or write to any other input device.
  - Don't change system files or GNOME settings on buildserver.
- **Clean room** (keys-defaults.md, Clean-room process).
  - Only the M8 inventory author may read Toshy. Its read-only reference
    copy is at `buildserver:~/toshy-reference/`, which holds
    `toshy_config.py`, `toshy_common/` and `xwaykeyz/`. Toshy is no longer
    installed.
  - Every other worker is told explicitly not to open any Toshy file, the
    inventory author's notes, or parity output. That covers the M9
    defaults author, every reviewer of M9, and all engine workers.
  - No Toshy text, code, comments or lists enter any repo. The clean-room
    scan (see Review) checks for this.
- **Review.** Get to working software first, then review it once, at the end
  (Brandon's direction, 2026-11-26).
  - **Per work item.** There is no code review. An item is done when its
    acceptance criteria are met and fmt, clippy and the tests pass on
    buildserver.
  - **The one exception is the clean-room scan.** It runs before every
    commit that touches M8, M9 or `tools/toshy-parity`, and it is not a
    code review. The coordinator, or a worker allowed to read Toshy,
    compares the diff against the Toshy reference for copied text,
    comments, names or lists. It runs per commit because Toshy text that
    lands in git history is painful to remove later.
  - **At the end: work item R.** Findings are resolved in one of three ways:
    - fixed, with a test when behavior changes,
    - rejected, with a written reason, or
    - recorded as a todo if it is out of scope.

## Work items

Each item lists its deliverable and its acceptance criteria. "Spec §X" means
the section of that name in keys.md, unless keys-defaults.md is named.

### M0: Workspace

- **Deliverable.** A cargo workspace in `cabbie/` with these crates:
  - `cabbie-config`: the TOML model and validation.
  - `cabbie-core`: the engine. Pure, with an injected clock.
  - `cabbie-devices`: device classification (pure) and the evdev/uinput
    backend. No macOS `cfg` gating is needed.
  - `cabbie-dbus`, `cabbie-kvm`, and the `cabbie` binary.

  It also contains `.gitignore`, a `justfile` and a README stub.
  - `just check` rsyncs the workspace to
    `buildserver:/home/tester/build/escapefromny/cabbie` and runs fmt,
    clippy and the tests there. It works the same whether it is invoked on
    mymacbook or on buildserver.
  - `just device-tests` runs the device integration tests on buildserver.
- **Accepted when:** both recipes pass on buildserver on an empty skeleton, and `cargo tree`
  shows no tokio.

### M1: Config model (Spec §Keymaps and modmaps, §Actions, §State, §Features and settings)

- **Deliverable.** Parsing and validation for all of the following:
  - the config files: `settings.toml`, `groups.toml`, `keymaps/*.toml` and
    `modmaps/*.toml`,
  - every `when` key and every action form,
  - chord syntax, covering both the left side (roles) and the right side
    (output modifiers),
  - state declarations.

  It also covers merging the shipped and user trees by filename, and errors
  that report file, line and column. `cabbie check [path]` is wired up.
- **Accepted when:** every rejected input has a test that asserts its error
  location, and regexes compile once, anchored and case-insensitive.

### M2: Engine core (Spec §Roles, §Pipeline, §Actions, §Focus and context)

- **Deliverable.**
  - Role tables for each keyboard type, including `pc_layout` and
    `multi_lang`, with role default outputs for each context.
  - Context resolution: `remote`, `terminal` or `gui`, plus groups,
    desktop and distro.
  - Ordered lookup across modmaps and keymaps, with first match winning.
  - Every action form, emitted into a recorded output stream. This covers
    chord, sequence, `bind`, `sleep_ms`, `text`, `unicode`, `ignore`,
    `pass`, `set` and `latch`, `multitap`, `launcher`, `exec` and
    `builtin`.
  - `cabbie test` is wired up.
- **Accepted when:** there are table tests for every row of the role
  tables, every action form and every `when` key.

### M3: Engine timing and safety (Spec §Modifier suspend, §Pointer awareness, §Bound output, §Key repeat, §Output, multipurpose, multitap, dead keys)

- **Deliverable.** The parts of the engine that depend on time:
  - Suspend and resume, including per-app timeouts.
  - The pointer resume and recency window.
  - Bound output that stays held across repeated presses.
  - Repeat: chords hold, sequences fire once, and a held combo is torn down
    correctly.
  - Throttle pacing (1 ms minimum, defaults 8/12).
  - Tap and hold for multipurpose keys.
  - Multitap counting.
  - One-shot state for dead keys.
  - Releasing every held output key on disable, focus change, device
    removal and shutdown.
- **Accepted when:** the stuck-key property test passes over at least 10,000
  generated cases. The test mixes random input streams with focus changes,
  suspends, binds and device removal. Every timing rule must also have a
  deterministic test on the fake clock.

### M4: Devices and serve (Spec §Devices, §Lifecycle)

- **Deliverable.**
  - Classification and keyboard-type resolution as pure functions over
    fixtures: capabilities, sysfs path, bus, name and IDs.
  - The Linux backend: grab, the uinput keyboard and pointer outputs,
    hotplug, forwarding non-key events from combo receivers, the one-shot
    EBUSY policy, and watching pointers without grabbing them.
  - The emergency release (Ctrl+Alt+Esc held 2 s, and F16).
  - `cabbie serve` wired end to end through traits, and
    `cabbie devices`.
- **Accepted when:**
  - Fixtures cover every device class listed in spec §Test plan
    "Devices".
  - The backend's pure parts are tested on buildserver.
  - Device integration tests pass on buildserver. They create
    `cabbie-test*` source keyboards and pointers through uinput, have
    cabbie grab them, and read cabbie's output device back. That covers
    grab, hotplug, combo-receiver forwarding, EBUSY and releasing every
    key on shutdown. In test mode cabbie refuses to grab any device not
    named `cabbie-test*`.

### M5: D-Bus, runtime state, notifications (Spec §D-Bus, §Features and settings, §Lifecycle)

- **Deliverable.**
  - The `com.escapefromny.cabbie1` service with every method and signal.
  - Runtime toggles persisted to `~/.local/state/cabbie/runtime.toml`.
  - Config hot reload that keeps the last good config.
  - Notifications through `org.freedesktop.Notifications`.
  - Diagnostics, by Shift-Option-Cmd-I double tap and by
    `cabbie context`.
- **Accepted when:** every method is tested against an in-process bus on
  buildserver, and no key data appears in any interface.

### M6: KVM watcher (Spec §Screen focus)

- **Deliverable.** The watcher for Deskflow, Synergy, Input Leap and Barrier:
  - process detection through `/proc`,
  - server-role detection,
  - log selection,
  - inotify follow with rotation and truncation,
  - falling back to focused on failure.
- **Accepted when:** fixture logs cover each product and each case in spec
  §Test plan "Screen focus".

### M7: Extension (Spec §GNOME extension), in the `extension` repo

- **Deliverable.**
  - `SetFocus` on focus and title changes, debounced to 50 ms.
  - The gnome-shell focus tuple pushed on overview and lock.
  - A "Mac keys" enable toggle in preferences that persists, and is
    re-applied on `NameOwnerChanged`.
  - The App menu "Mac keys" submenu with the enable toggle, feature flags,
    `capslock_mode` and `option_chars`.
- **Accepted when:** the extension builds, its existing tests still pass,
  and new logic that can be unit-tested is tested. The extension can't run
  headless, so GNOME behavior is checked in M11.

### M8: Behavior inventory (keys-defaults.md, Clean-room process step 1)

This is the only work item allowed to read Toshy.

- **Deliverable.** `escapefromny/docs/specs/keys-inventory/*.md`, one file
  per app or area. It covers every behavior in Toshy config `20260726` as
  installed on buildserver, written in the author's own words. Each entry
  gives the context, the Mac shortcut, the intended effect, the Linux
  keystrokes and the reason. App identifiers are stated as facts, and the
  intentional divergences are noted.
- **Accepted when:**
  - The author's coverage table maps all 198 Toshy keymaps and modmaps to
    inventory entries. The table is kept outside the repos, since it names
    Toshy's keymaps.
  - The clean-room scan passes.
  - Anything the M9 author finds ambiguous or missing comes back to this
    item as an inventory fix.

This item can run in parallel with M1–M6.

### M9: Shipped defaults (keys-defaults.md), after M2, M3 and M8

The author must not read Toshy.

- **Deliverable.**
  - `cabbie/defaults/` (the shipped TOML tree), written only from the
    inventory and the specs.
  - Inventory tests generated from the inventory and committed.
  - Named tests for every lesson.
- **Accepted when:**
  - Every inventory entry has a passing test.
  - `cabbie check` passes on the tree.
  - The clean-room scan passes.

### M10: Tooling and install (Spec §Permissions and install, §Test plan "Local parity check")

- **Deliverable.**
  - `cabbie doctor` with every check listed in the spec.
  - Install assets in `cabbie/install/`: the udev rule, the libinput quirk,
    the `modules-load.d` entry, the systemd user unit, and a script that
    applies the two GNOME settings.
  - A `just install` recipe that installs them and the shipped tree
    (`defaults/` to `/usr/share/escapefromny/keys/`), and an uninstall that
    removes them. cabbie owns every file it installs; the EscapeFromNY
    package only calls cabbie's install (Brandon, 2026-11-27).
  - `tools/toshy-parity`, which contains no Toshy data and is committed
    without output.
- **Accepted when:**
  - The doctor checks are unit-tested against fake system state.
  - The install assets match the spec's list in §Permissions and install.
  - The parity script runs read-only on buildserver against Toshy and
    `cabbie test`, and its gap report goes to the M8 author's successor
    for inventory updates. The report is never committed.

### R: Final review, after M0 through M10

- **Scope.** One review of everything: the cabbie workspace, the extension
  changes, the shipped defaults and the install assets. It runs against both
  specs and this plan, using `code-reviewer` agents. Reviewers of the
  defaults must not read Toshy.
- **Process.**
  1. A full review.
  2. Fix rounds, each followed by a re-review of the fixes and what they
     touch.
  3. Stop when a round finds no new correctness or safety issue.
  4. One fresh full review as the exit gate.
- **Accepted when:** the exit gate passes, and every finding is fixed,
  rejected with a reason, or recorded as a todo.

### M11: Acceptance and cutover (Brandon)

This is not part of the loop.

- **Steps.** Install on buildserver, cut over from Toshy, then run the
  manual acceptance list in spec §Test plan.
- **The loop stops before this.** After R, it delivers a written acceptance
  checklist and a cutover runbook in `cabbie/docs/acceptance.md`.

## Order and parallelism

```
M0 → M1 → M2 → M3 → M9
          M2 → M4 → M5 → M10
               M4 → M6
M5 → M7
M8 (parallel from the start) → M9
M0–M10 → R → acceptance.md
```

## Done means

- Every work item from M0 through M10, plus R, is accepted.
- Every repo's `tester/cabbie-0.1` branch is green on `just check` on
  buildserver.
- `docs/acceptance.md` is ready.
- The loop's final report lists every finding and how it was resolved, the
  todos it recorded, and anything that needs Brandon.
