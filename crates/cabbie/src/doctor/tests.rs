use std::fs;

use super::fake::{Fake, ok};
use super::*;

const SHOW: &str = "systemctl --user show cabbie.service --property=LoadState,UnitFileState,ActiveState,FragmentPath";
const UNIT_PATH: &str = "/usr/local/lib/systemd/user/cabbie.service";

/// A machine where the installer ran and everything is as the spec wants.
fn healthy() -> Fake {
    let shipped = cabbie_config::SHIPPED_ROOT;
    Fake::new()
        .file(&format!("{shipped}/settings.toml"), "")
        .file(&format!("{shipped}/groups.toml"), "")
        .file(&format!("{shipped}/keymaps/90-general-gui.toml"), "")
        .file(&format!("{shipped}/modmaps/40-roles.toml"), "")
        .tree(
            shipped,
            Ok(system::Loaded {
                keymaps: 1,
                modmaps: 1,
            }),
        )
        .file(
            "/etc/udev/rules.d/70-cabbie-input.rules",
            include_str!("../../../../install/70-cabbie-input.rules"),
        )
        .file("/etc/modules-load.d/uinput.conf", include_str!("../../../../install/uinput.conf"))
        .file(checks::hid_apple::CONF, include_str!("../../../../install/hid-apple.conf"))
        .file(checks::hid_apple::PARAM, "1\n")
        .dir(&format!("{}/0003:05AC:024F.0006", checks::hid_apple::DRIVER))
        .file(
            &format!("{}/0003:05AC:024F.0006/uevent", checks::hid_apple::DRIVER),
            "HID_NAME=Keychron Keychron K3\n",
        )
        .file(checks::quirk::LOCAL, include_str!("../../../../install/cabbie.quirks"))
        .file(UNIT_PATH, include_str!("../../../../install/cabbie.service"))
        .file("/etc/group", "input:x:994:tester\n")
        .file("/etc/passwd", "tester:x:1000:1000::/home/tester:/bin/zsh\n")
        .file("/proc/self/status", "Uid:\t1000\nGid:\t1000\nGroups:\t994 1000\n")
        .stat("/dev/uinput", 0, 994, 0o660)
        .stat("/dev/input/event0", 0, 994, 0o660)
        .stat(BINARY, 0, 0, 0o755)
        .process(1, "systemd", &["/sbin/init"])
        .process(2, "ibus-daemon", &["/usr/bin/ibus-daemon"])
        .cmd(
            SHOW,
            ok(&format!(
                "LoadState=loaded\nUnitFileState=enabled\nActiveState=active\nFragmentPath={UNIT_PATH}\n"
            )),
        )
        .cmd("gsettings get org.gnome.mutter overlay-key", ok("''\n"))
        .cmd(
            "gsettings get org.gnome.shell.keybindings toggle-overview",
            ok("['<Shift><Control>space']\n"),
        )
        .cmd("gsettings get org.gnome.desktop.input-sources xkb-options", ok("@as []\n"))
        .cmd("gsettings get org.gnome.desktop.interface gtk-im-module", ok("''\n"))
        .cmd(
            "gnome-extensions info snake@escapefromny",
            ok("snake@escapefromny\n  Enabled: Yes\n  State: ACTIVE\n"),
        )
        .env("XDG_SESSION_TYPE", "wayland")
        .daemon("gnome", "ubuntu", Some(49))
        .home("/home/tester")
}

fn us() -> OptionCharsSource {
    OptionCharsSource {
        value: OptionChars::Us,
        note: None,
    }
}

fn no_roots() -> Vec<PathBuf> {
    vec![PathBuf::from("/nonexistent/cabbie-doctor-test-root")]
}

#[test]
fn a_healthy_install_passes_every_check() {
    let findings = findings(&healthy(), false, &us());
    let names: Vec<_> = findings.iter().map(|f| f.name).collect();
    assert_eq!(
        names,
        [
            "shipped keymaps",
            "udev rule",
            "uinput module",
            "hid_apple",
            "libinput quirk",
            "cabbie.service",
            "desktop",
            "overlay-key",
            "toggle-overview",
            "input group",
            "xkb options",
            "toshy",
            "extension",
            "ibus",
            "firefox",
        ]
    );
    for f in &findings {
        assert_eq!(f.status, Status::Pass, "{f:?}");
    }
}

#[test]
fn run_exits_zero_when_nothing_fails_and_prints_the_report() {
    let mut out = Vec::new();
    assert_eq!(run(&healthy(), false, &no_roots(), &mut out), 0);
    let out = String::from_utf8(out).unwrap();
    assert_eq!(out.lines().count(), 16, "{out}");
    assert!(
        out.lines().take(15).all(|l| l.starts_with("PASS  ")),
        "{out}"
    );
    assert!(out.ends_with("15 passed, 0 warnings, 0 failed\n"));
}

#[test]
fn warnings_alone_do_not_fail_the_run() {
    let sys = healthy()
        .file(
            "/home/tester/.mozilla/firefox/profiles.ini",
            "[Profile0]\nPath=p\n",
        )
        .env("GTK_IM_MODULE", "xim");
    let mut out = Vec::new();
    assert_eq!(run(&sys, false, &no_roots(), &mut out), 0);
    let out = String::from_utf8(out).unwrap();
    assert!(out.ends_with("13 passed, 2 warnings, 0 failed\n"), "{out}");
}

#[test]
fn an_empty_machine_fails_and_exits_one() {
    let mut out = Vec::new();
    assert_eq!(
        run(&Fake::new(), false, &no_roots(), &mut out),
        crate::EXIT_FAILURE
    );
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("FAIL  udev rule"), "{out}");
    assert!(out.contains("FAIL  shipped keymaps"), "{out}");
    assert!(
        out.contains("fix: `sh install/install.sh install --with-keys`"),
        "{out}"
    );
}

#[test]
fn one_failure_is_enough() {
    let sys = healthy().cmd(
        "gsettings get org.gnome.mutter overlay-key",
        ok("'Super_L'\n"),
    );
    let mut out = Vec::new();
    assert_eq!(run(&sys, false, &no_roots(), &mut out), crate::EXIT_FAILURE);
    assert!(
        String::from_utf8(out)
            .unwrap()
            .ends_with("14 passed, 0 warnings, 1 failed\n")
    );
}

#[test]
fn a_unit_without_the_stop_timeout_fails_the_run() {
    let unit = include_str!("../../../../install/cabbie.service").replace("TimeoutStopSec=5\n", "");
    let sys = healthy().file(UNIT_PATH, &unit);
    let mut out = Vec::new();
    assert_eq!(run(&sys, false, &no_roots(), &mut out), crate::EXIT_FAILURE);
    let out = String::from_utf8(out).unwrap();
    assert!(
        out.contains("FAIL  cabbie.service")
            && out.contains(&format!("{UNIT_PATH}: TimeoutStopSec is not 5")),
        "{out}"
    );
    assert!(out.ends_with("14 passed, 0 warnings, 1 failed\n"), "{out}");
}

#[test]
fn a_daemon_without_a_desktop_fails_the_run() {
    let sys = healthy().daemon("", "ubuntu", None);
    let mut out = Vec::new();
    assert_eq!(run(&sys, false, &no_roots(), &mut out), crate::EXIT_FAILURE);
    let out = String::from_utf8(out).unwrap();
    assert!(
        out.contains("FAIL  desktop") && out.contains("the running cabbie detected no desktop"),
        "{out}"
    );
    assert!(out.ends_with("14 passed, 0 warnings, 1 failed\n"), "{out}");
}

#[test]
fn doctor_never_runs_anything_but_queries() {
    let sys = Fake::new();
    let _ = findings(&sys, true, &us());
    let sys2 = healthy().answer("é");
    let _ = findings(&sys2, true, &us());
    for line in sys.ran.borrow().iter().chain(sys2.ran.borrow().iter()) {
        let mut words = line.split(' ');
        let program = words.next().unwrap();
        let args: Vec<&str> = words.collect();
        assert!(real::is_read_only(program, &args), "{line}");
    }
    assert_eq!(sys2.asked.borrow().len(), 1);
}

/// A temporary config tree with this `settings.toml`, removed on drop.
struct Tree(PathBuf);

impl Tree {
    fn new(tag: &str, settings: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("cabbie-doctor-tree-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("settings.toml"), settings).unwrap();
        Tree(dir)
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn option_chars_comes_from_the_config() {
    assert_eq!(option_chars(&no_roots()), us());
    let off = Tree::new("off", "[settings]\noption_chars = \"off\"\n");
    assert_eq!(
        option_chars(std::slice::from_ref(&off.0)).value,
        OptionChars::Off
    );
    let abc = Tree::new("abc", "[settings]\noption_chars = \"abc\"\n");
    assert_eq!(
        option_chars(&[off.0.clone(), abc.0.clone()]).value,
        OptionChars::Abc
    );
}

#[test]
fn a_broken_config_assumes_the_default_and_says_why() {
    let bad = Tree::new("bad", "[settings]\noption_chars = \"uk\"\n");
    let got = option_chars(std::slice::from_ref(&bad.0));
    assert_eq!(got.value, OptionChars::Us);
    let note = got.note.unwrap();
    assert!(note.starts_with("the config has errors, first "), "{note}");
    assert!(note.contains("settings.toml:2:16"), "{note}");
}
