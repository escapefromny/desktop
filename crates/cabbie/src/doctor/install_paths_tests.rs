//! The doctor checks the paths the installer writes, and its fixes name
//! the installer as it is invoked: both held to install/install.sh.

use super::checks::{hid_apple, modules, quirk, udev};
use super::{BINARY, EXTENSION_UUID, INSTALL, UNIT};

const SCRIPT: &str = include_str!("../../../../install/install.sh");

fn assigned(name: &str) -> &'static str {
    let line = format!("\n{name}=");
    let at = SCRIPT
        .find(&line)
        .unwrap_or_else(|| panic!("install.sh sets {name}"));
    let rest = &SCRIPT[at + line.len()..];
    &rest[..rest.find('\n').unwrap()]
}

#[test]
fn the_doctor_checks_the_paths_the_installer_writes() {
    assert_eq!(assigned("CABBIE_EXE"), BINARY);
    assert_eq!(
        assigned("CABBIE_UNIT"),
        format!("/usr/local/lib/systemd/user/{UNIT}")
    );
    assert_eq!(
        assigned("RULE"),
        format!("{}/70-cabbie-input.rules", udev::RULE_DIRS[0])
    );
    assert_eq!(assigned("MODULES"), modules::CONF);
    assert_eq!(assigned("MODPROBE"), hid_apple::CONF);
    assert_eq!(assigned("FNMODE"), hid_apple::PARAM);
    assert_eq!(assigned("QUIRKS"), quirk::LOCAL);
    assert_eq!(
        format!("{}/keys", assigned("SHARE")),
        cabbie_config::SHIPPED_ROOT
    );
    assert_eq!(assigned("UUID"), EXTENSION_UUID);
}

#[test]
fn the_fix_is_the_installer_with_the_keys_part() {
    let usage = "usage: sh install/install.sh install|uninstall [--dry-run] \
                 [--with-keys|--without-keys]";
    assert!(SCRIPT.contains(usage), "install.sh's usage changed");
    assert_eq!(INSTALL, "`sh install/install.sh install --with-keys`");
}
