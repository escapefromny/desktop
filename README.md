# EscapeFromNY

The code of EscapeFromNY: snake (the daemon), cabbie (Mac keys) and the
GNOME Shell extension, with the plans and loop records. The rest of this
file is cabbie's README.

| Path | What |
|---|---|
| `crates/snake/` | snake, the daemon (menus, borders, dock services): package `escapefromny`, binary `snake` |
| `crates/cabbie*/` | cabbie's crates (see Crates below) |
| `crates/gtk4-menus/` | the GTK 4 menus GIO module, an install option (see GTK 4 menus below) |
| `crates/efnyui/` | what the menu bar and the dock share on the screen, their menus first ([README](crates/efnyui/README.md)) |
| `crates/hauk/` | hauk, which GNOME Shell loads so that Chrome, Electron and Qt apps on Wayland can say where their menus are ([README](crates/hauk/README.md)) |
| `extension/` | the GNOME Shell extension (TypeScript), with its own justfile for building and testing |
| `install/` | the one installer, for snake, the extension, the data snapshot and the Mac keys ([install/README.md](install/README.md)) |
| `crates/install-tests/` | the installer's tests |
| `scripts/`, `tools/` | cabbie's gate and tools; `tools/configs_dir.rs` is how tests find the data repo |
| `docs/` | plans, specs and acceptance checklists |

The data snake and cabbie read (curated menus, accelerator tables, border
configs, and cabbie's shipped keys tree, once `defaults/` here) is in the
configs repo, each format described in its `FORMAT.md`. Tests and tools
find it through `EFNY_CONFIGS_DIR`, an absolute path to its checkout;
unset, it is `configs` beside this repository (`../configs`). A test that
needs the data and cannot find it fails with a message naming the
variable; it never skips. `scripts/remote.sh` copies it to the build host
with the workspace.

`Cargo.toml` is one workspace with cabbie's crates and snake, and one
`Cargo.lock`. The gates stay per component: `just check` runs cabbie's
(`scripts/check.sh`, every package but snake); snake's is `cargo build`,
`test` and `clippy` with `-p escapefromny`; the extension's runs in
`extension/`.

## GTK 4 menus

GTK 4 apps export no menubar, so snake has little to show for them. The
GTK 4 menus option installs a GIO module (`crates/gtk4-menus`) that GIO
loads into each GTK 4 app and that exports the app's own menus (its menu
buttons) as its menubar; snake shows it like any exported menu, and a
curated menu still wins. It is off by default:

```sh
sh install/install.sh install --with-gtk4-menus     # takes effect once all your sessions have ended
sh install/install.sh install --without-gtk4-menus  # remove it
```

It takes effect once all your sessions have ended (or after a reboot);
with linger, after a reboot.

To turn it off without uninstalling, run an app with `EFNY_GTK4_MENUS=0`,
or create `~/.config/escapefromny/gtk4-menus.disabled` for every app
started after it. Flatpak and snap apps do not get it.
[install/README.md](install/README.md) (The GTK 4 menus option) has the
details and recovery from a text console;
[crates/gtk4-menus/README.md](crates/gtk4-menus/README.md) has the design
and its limitations.

# cabbie

cabbie gives Linux desktops Mac-style keyboard behavior. It reads keyboards
through evdev, remaps keys according to the focused app, the keyboard type
and a TOML config tree, and writes the result to a uinput device. It runs as
a single binary on `std::thread` and channels, with no async runtime, and is
installed as part of the EscapeFromNY package.

Status: 0.2.0. Every subcommand works: `serve` (with the D-Bus service, hot
reload, notifications and the KVM watcher), `devices`, `check`, `test`,
`context` and `doctor`.

## Crates

| Crate | Responsibility |
|---|---|
| `crates/cabbie-config` | TOML config model, tree merging and validation |
| `crates/cabbie-core` | The pure remapping engine, driven by an injected clock |
| `crates/cabbie-devices` | Device classification (pure) and the Linux evdev/uinput backend |
| `crates/cabbie-dbus` | The `com.escapefromny.cabbie1` session-bus interface |
| `crates/cabbie-kvm` | Screen-focus watcher for keyboard-sharing software |
| `crates/cabbie` | The binary: `serve`, `devices`, `check`, `test`, `context`, `doctor` |
| `tools/toshy-parity` | The local parity check against a Toshy config (output is never committed) |

cabbie is Linux-only. Nothing builds or runs on the Mac; every build and
test happens on buildserver.

## Install

```sh
sh install/install.sh install --with-keys   # EscapeFromNY with the Mac keys: cabbie, its keymaps, udev rule, uinput, libinput quirk, user unit, GNOME settings
sh install/install.sh install --dry-run     # print the commands instead
cabbie doctor                               # verify the installation; --non-interactive skips the IBus typing test
```

The installer builds cabbie, snake and the extension fresh from this
checkout, installs cabbie to `/usr/local/bin/cabbie`, replaces the shipped
config tree at `/usr/share/escapefromny/keys` with the configs checkout's
`keys/`, calls sudo for the system files, and enables `cabbie.service` for
the current user. `DESTDIR=<dir>` stages the files there without sudo and
skips every live step. `sh install/install.sh uninstall` reverses it.
[install/README.md](install/README.md) lists every asset, where it goes and
why, the Mac keys option, and the output device names (`cabbie keyboard`,
`cabbie pointer`) the libinput quirk depends on.

`cabbie doctor` checks each item of keys.md, Permissions and install, plus
the `input` group, modifier-reassigning XKB options, Toshy, the EscapeFromNY
extension, IBus (when `option_chars` is not `off`) and Firefox's
`ui.key.menuAccessKeyFocuses`. Each check prints PASS, WARN or FAIL with a
reason and a fix; any FAIL makes it exit 1. It only reads: files, `/proc`,
and the queries `gsettings get`, `gnome-extensions info` and `systemctl [--user]
show`/`list-units`/`list-unit-files`, and refuses to run anything
else.

## Devices

`cabbie devices` lists every input device, how it is classified and why.
cabbie grabs keyboards and watches pointers. Virtual devices (bus
`BUS_VIRTUAL`, or uinput devices under `/devices/virtual/input/` such as
RustDesk, ydotool and cabbie's own outputs) are left alone unless a
`devices.include` rule names them. Bluetooth keyboards, which BlueZ creates
through uhid, report their real bus and are grabbed like any other.
Keyboards in a virtual machine (virtio, QEMU) report `BUS_VIRTUAL`, so a VM
guest needs an include rule for its keyboard.

A keyboard with a key or button down is not grabbed until everything on it
is released: a grab would keep the desktop from ever seeing that key's
release, and it would repeat. Until then the keyboard works as it does
without cabbie, and cabbie acts on nothing from it. This covers starting
cabbie (`systemctl --user restart cabbie` typed in a terminal, with Enter
still down), plugging a keyboard in, enabling cabbie and a reload that
newly includes a keyboard. A key that never comes up leaves that keyboard
ungrabbed; the log says so once, and the diagnostics dump (F15) shows it
as `AwaitingRelease`.

## Checks

```sh
just check          # fmt, clippy, tests, no-tokio guard, script self-tests
just device-tests   # every device integration test
```

Both recipes run `scripts/remote.sh`, which rsyncs the workspace, with
`--delete` and excluding `target/` and `.git/`, to
`buildserver:~/build/escapefromny/<checkout>` and runs cargo
there as `~/.cargo/bin/cargo`. `<checkout>` is the name of the
local checkout's directory, so the main checkout uses `.../cabbie` and a
worktree `cabbie-wt-M1` uses `.../cabbie-wt-M1`. Override the host with
`CABBIE_REMOTE_HOST`, the user whose home it is with `CABBIE_REMOTE_USER`
and the directory with `CABBIE_REMOTE_DIR`.

rsync compares content, not mtimes, and gives each file it writes the time
of the sync, so a changed file is always newer than the remote build: cargo
rebuilds by mtime, and a change copied with its own older mtime (a restored
file, a cherry-pick, a shared remote dir) would otherwise test the previous
build. Unchanged files keep their mtime. rsync's ssh runs in batch mode, so
nothing can prompt.

They work the same on the Mac and on buildserver. On buildserver the script
skips ssh: it rsyncs locally into the build directory, or, when invoked from
the build directory itself, runs in place. It never builds from
`~/work`, the Syncthing folder shared with the Mac, and refuses a
remote directory that does not resolve to itself on buildserver, since a
symlink on the way could lead into that folder.

- **The gate.** `just check` runs `scripts/check.sh` on buildserver. Its
  stages are fmt, clippy with `-D warnings` over every target (including the
  `device` test target, by name), `cargo test --workspace`, a guard that
  fails if Tokio appears anywhere in the dependency tree, and the script
  self-tests. Every cargo call but fmt passes `--locked`, so a committed
  `Cargo.lock` that is out of date fails the gate instead of being
  rewritten in the build copy. `scripts/test-remote.sh` tests the scripts
  with stub ssh, rsync and cargo, `scripts/test-device-target.sh` proves
  with the real cargo that the device target is linted and is run only by
  `device-tests`, and `scripts/test-locked.sh` proves with the real cargo
  that a stale lock fails every stage that resolves dependencies. `scripts/test-parity-tool.sh` runs the unit tests of
  `tools/toshy-parity` (see its README). On buildserver the gate can also be run directly:
  `CARGO=~/.cargo/bin/cargo sh scripts/check.sh [stage...]`.
- **The lock.** A run holds `<remote dir>.lock` while it syncs and tests, so
  two runs never test each other's tree. A run that finds the lock held is
  refused and told who holds it. The lock is released on exit, including
  on INT, TERM and HUP. A run killed outright leaves it behind; remove it by
  hand once no run is using the directory.
- **Refusals.** Because of `--delete`, the script refuses a remote
  directory that is not absolute and normalized, is fewer than three levels
  deep, lies under `~/work`, or is non-empty without
  `scripts/check.sh`.

## Device integration tests

Unit tests never open a real `/dev/input` or `/dev/uinput` device; they use
traits and fakes. Device integration tests do create real uinput devices,
so they follow one convention (see `cabbie_devices::linux::device_test`):

- They live in the `device` test target, `crates/cabbie-devices/tests/`,
  which is declared `test = false`. Plain `cargo test` never builds or runs
  it, so device tests need no `#[ignore]`.
- Each starts with `if !device_test::enabled() { return; }`. The guard lets
  the test run only when `CABBIE_DEVICE_TESTS=1` is set and
  `/etc/udev/rules.d/71-cabbie-test-ignore.rules` exists. Otherwise it
  writes `SKIPPED device test <name>: <reason>` to stderr, uncaptured, and
  the test returns without touching a device.
- They create only uinput devices named `cabbie-test*`, and never open,
  grab or write to any other input device.

`just device-tests` checks buildserver for the rule. Without it, the host is
reported as skipped, which is not a failure. With it, the recipe runs
`scripts/device-tests.sh` there: `CABBIE_DEVICE_TESTS=1 cargo test --locked
-p cabbie-devices --test device -- --include-ignored`. It prints how many
device tests ran, passed, failed, were ignored, were filtered out and were
skipped by the guard, and fails unless every test in the target ran and
passed, and at least one did.

The tests run cabbie's real serve path (`cabbie_devices::serve`) in test
mode. Each test picks its own prefix, `cabbie-test-<pid>-<n><tag>`, names
its source keyboards, combo receivers and mice under it, and has cabbie name
its outputs `<prefix> output keyboard` and `<prefix> output pointer`. In test
mode cabbie reads every device's name from sysfs and refuses to open
anything not under the prefix; the refusal is in the open-and-grab path
itself (`cabbie_devices::linux::open`), not a filter in the tests, and the
tests open their own devices through the same guard. Each test checks at the
end that none of its devices is left in `/proc/bus/input/devices`. They
cover grabbing and remapping, two keyboards merged, combo-receiver pointer
forwarding, watching a pointer without grabbing it, a key or button held
when cabbie starts or is enabled (a reader without a grab stands in for the
desktop and must see its release), hotplug, EBUSY, unplugging mid-chord,
`SetEnabled`, and releasing every held key on shutdown.

## License

MIT; see [LICENSE](LICENSE). The two test fixtures in
`crates/snake/tests/fixtures/harvest/papers-50/` come from GNOME's Papers and
keep its license, GPL-2.0-or-later. What the dock links is listed in
[crates/dock/THIRD-PARTY.md](crates/dock/THIRD-PARTY.md).
