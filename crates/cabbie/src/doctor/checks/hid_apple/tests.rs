use super::*;
use crate::doctor::fake::Fake;
use crate::doctor::report::Status;

const K3: &str = "/sys/bus/hid/drivers/apple/0003:05AC:024F.0006";
const K3_FN: &str = "/sys/bus/hid/drivers/apple/0003:05AC:024F.0007";
const UEVENT: &str = "DRIVER=apple\nHID_NAME=Keychron Keychron K3\n";

/// A Keychron K3 in Mac mode (two interfaces), hid_apple at `fnmode`, and
/// cabbie's file installed.
fn keychron(fnmode: &str) -> Fake {
    Fake::new()
        .file(PARAM, &format!("{fnmode}\n"))
        .dir(K3)
        .dir(K3_FN)
        .file(&format!("{K3}/uevent"), UEVENT)
        .file(&format!("{K3_FN}/uevent"), UEVENT)
        .file(&format!("{DRIVER}/bind"), "")
        .file(CONF, SHIPPED)
}

#[test]
fn the_shipped_file_sets_fnmode_1() {
    assert_eq!(fnmode_option(SHIPPED).as_deref(), Some("1"));
}

#[test]
fn parsing_reads_hid_apple_options_only_and_takes_the_last() {
    assert_eq!(
        fnmode_option("options hid-apple swap_opt_cmd=1 fnmode=2\n").as_deref(),
        Some("2")
    );
    assert_eq!(
        fnmode_option("options hid_apple fnmode=2\n  options hid_apple fnmode=0\n").as_deref(),
        Some("0")
    );
    assert_eq!(fnmode_option("# options hid_apple fnmode=2\n"), None);
    assert_eq!(fnmode_option("options hid_appleir fnmode=2\n"), None);
    assert_eq!(fnmode_option("options hid_apple iso_layout=0\n"), None);
    assert_eq!(fnmode_option("install hid_apple fnmode=2\n"), None);
}

#[test]
fn media_keys_first_for_the_keyboard_passes_and_names_it_once() {
    let f = check(&keychron("1"));
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert_eq!(
        f.reason,
        format!("fnmode is 1 (media keys first) for Keychron Keychron K3, set at boot by {CONF}")
    );
}

#[test]
fn a_device_without_a_name_is_named_by_its_entry() {
    let sys = Fake::new()
        .file(PARAM, "3\n")
        .dir(K3)
        .file(&format!("{DRIVER}/bind"), "")
        .file(CONF, SHIPPED);
    let f = check(&sys);
    assert!(f.reason.contains("for 0003:05AC:024F.0006;"), "{f:?}");
}

#[test]
fn auto_mode_with_a_keyboard_fails_with_the_install_fix() {
    let f = check(&keychron("3"));
    assert_eq!(f.status, Status::Fail, "{f:?}");
    assert_eq!(
        f.reason,
        "fnmode is 3 (auto: F1-F12 first on keyboards not made by Apple) \
         for Keychron Keychron K3; a Mac puts media keys first"
    );
    assert_eq!(
        f.fix.unwrap(),
        format!(
            "`sh install/install.sh install --with-keys` (installs {CONF} and sets fnmode=1 now)"
        )
    );
}

#[test]
fn every_mode_but_1_is_reported() {
    for (mode, meaning) in [
        ("0", "Fn disabled"),
        ("2", "F1-F12 first"),
        ("7", "not a mode hid_apple knows"),
    ] {
        let f = check(&keychron(mode));
        assert_eq!(f.status, Status::Fail, "{mode}");
        assert!(
            f.reason
                .starts_with(&format!("fnmode is {mode} ({meaning})")),
            "{f:?}"
        );
    }
}

#[test]
fn the_module_loaded_without_a_keyboard_only_warns() {
    let f = check(&Fake::new().file(PARAM, "3\n"));
    assert_eq!(f.status, Status::Warn, "{f:?}");
    assert!(f.reason.ends_with(
        "(auto: F1-F12 first on keyboards not made by Apple); a Mac puts media keys first"
    ));
    assert!(
        f.fix
            .unwrap()
            .starts_with("`sh install/install.sh install --with-keys`")
    );
}

#[test]
fn no_module_passes_whether_or_not_the_file_is_installed() {
    for sys in [Fake::new(), Fake::new().file(CONF, SHIPPED)] {
        let f = check(&sys);
        assert_eq!(f.status, Status::Pass, "{f:?}");
        assert_eq!(
            f.reason,
            "hid_apple is not loaded, so no keyboard needs fnmode"
        );
    }
}

#[test]
fn a_changed_file_is_reported_with_or_without_the_module() {
    let changed = format!("{SHIPPED}options hid_apple swap_opt_cmd=1\n");
    for sys in [
        Fake::new().file(CONF, &changed),
        keychron("1").file(CONF, &changed),
    ] {
        let f = check(&sys);
        assert_eq!(f.status, Status::Warn, "{f:?}");
        assert_eq!(
            f.reason,
            format!("{CONF} differs from cabbie's hid-apple.conf")
        );
        assert_eq!(
            f.fix.unwrap(),
            "`sh install/install.sh install --with-keys` (replaces it)"
        );
    }
}

#[test]
fn set_now_but_not_at_boot_warns() {
    let f = check(&Fake::new().file(PARAM, "1\n").dir(K3));
    assert_eq!(f.status, Status::Warn, "{f:?}");
    assert_eq!(
        f.reason,
        "fnmode is 1 now, but no modprobe.d file sets it for the next boot"
    );
    assert!(f.fix.unwrap().contains(CONF));
}

#[test]
fn a_later_file_that_overrides_cabbies_is_named() {
    // modprobe reads every directory's files in one name order, so
    // hid_apple.conf comes after cabbie-hid-apple.conf and wins.
    let other = "/usr/lib/modprobe.d/hid_apple.conf";
    let f = check(&keychron("1").file(other, "options hid_apple fnmode=2\n"));
    assert_eq!(f.status, Status::Warn, "{f:?}");
    assert_eq!(
        f.reason,
        format!("fnmode is 1 now, but {other} sets it to 2 (F1-F12 first) at boot")
    );
    assert_eq!(
        f.fix.unwrap(),
        format!("remove the fnmode option from {other}")
    );
}

#[test]
fn an_earlier_file_is_overridden_by_cabbies() {
    let f =
        check(&keychron("1").file("/etc/modprobe.d/apple.conf", "options hid_apple fnmode=2\n"));
    assert_eq!(f.status, Status::Pass, "{f:?}");
}

#[test]
fn a_file_masked_in_etc_does_not_count() {
    let other = "/usr/lib/modprobe.d/hid_apple.conf";
    let sys = keychron("1")
        .file(other, "options hid_apple fnmode=2\n")
        .file("/etc/modprobe.d/hid_apple.conf", "");
    assert_eq!(check(&sys).status, Status::Pass);
}

#[test]
fn another_file_setting_1_at_boot_passes_without_cabbies() {
    let other = "/etc/modprobe.d/hid_apple.conf";
    let sys = Fake::new()
        .file(PARAM, "1\n")
        .dir(K3)
        .file(other, "options hid_apple fnmode=1\n");
    let f = check(&sys);
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert!(
        f.reason.ends_with(&format!("set at boot by {other}")),
        "{f:?}"
    );
}
