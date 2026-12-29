//! The files the installer installs as they are, held to what reads them:
//! its paths block to these tests' paths, snake's unit to snake, and the
//! dock and menu bar hosts' program paths to theirs.

mod support;

use std::collections::HashMap;
use std::fs;

use support::*;

/// The installer's paths block, `NAME=value` for each assignment.
fn paths_block() -> HashMap<String, String> {
    let script = asset("install.sh");
    let block = script
        .split_once("# --- paths")
        .and_then(|(_, rest)| rest.split_once("# --- end paths ---"))
        .expect("install.sh has a paths block")
        .0;
    block
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

#[test]
fn the_paths_block_holds_the_paths_these_tests_check() {
    let paths = paths_block();
    let want = [
        ("SNAKE_EXE", SNAKE_EXE),
        ("SNAKE_UNIT", SNAKE_UNIT),
        ("CABBIE_EXE", CABBIE_EXE),
        ("CABBIE_UNIT", CABBIE_UNIT),
        ("EFNY_DOCK_EXE", EFNY_DOCK_EXE),
        ("EFNY_MENUBAR_EXE", EFNY_MENUBAR_EXE),
        ("HAUK_SO", HAUK_SO),
        ("EFNY_SETTINGS_EXE", EFNY_SETTINGS_EXE),
        ("SETTINGS_DESKTOP", SETTINGS_DESKTOP),
        ("SETTINGS_ICONS", SETTINGS_ICONS),
        ("SHARE", SHARE),
        ("RULE", RULE),
        ("MODULES", MODULES),
        ("MODPROBE", MODPROBE),
        ("QUIRKS", QUIRKS),
        ("FNMODE", FNMODE),
        ("INITRD", "/boot/initrd.img-$(uname -r)"),
        ("GTK4_SO", GTK4_SO),
        ("ENVD_ETC", ENVD_ETC),
        ("ENVD_RUN", "/run/environment.d"),
        ("ENVD_LOCAL", "/usr/local/lib/environment.d"),
        ("ENVD_USR", ENVD_USR),
    ];
    let mut got: Vec<(&str, &str)> = paths
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    got.sort_unstable();
    let mut want = want.to_vec();
    want.sort_unstable();
    assert_eq!(got, want);
}

/// A unit's `key=value` lines; a later line wins, as systemd's would for
/// these single-valued keys.
fn unit_keys(name: &str) -> HashMap<String, String> {
    asset(name)
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with('['))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .collect()
}

#[test]
fn the_snake_unit_starts_the_installed_binary_and_waits_for_its_last_bus_name() {
    let keys = unit_keys("snake.service");
    assert_eq!(keys["ExecStart"], SNAKE_EXE);
    assert!(asset("snake.service").contains(&format!("# Installed to {SNAKE_UNIT} ")));

    assert_eq!(keys["Type"], "dbus");
    // snake claims its names in order (src/bus_names.rs); the unit must wait
    // for the last, so that owning it means owning them all.
    let names = fs::read_to_string(repo_root().join("crates/snake/src/bus_names.rs")).unwrap();
    let list = names
        .split_once("pub const NAMES: [&str; 2] = [")
        .and_then(|(_, rest)| rest.split_once("];"))
        .expect("bus_names.rs declares NAMES")
        .0;
    let last = list
        .rsplit(',')
        .map(str::trim)
        .find(|n| !n.is_empty())
        .unwrap();
    assert_eq!(last, format!("\"{}\"", keys["BusName"]));

    // A taken name is not worth restarting for.
    let code = format!(
        "pub const EXIT_NAME_TAKEN: i32 = {};",
        keys["RestartPreventExitStatus"]
    );
    assert!(
        names.contains(&code),
        "RestartPreventExitStatus must be EXIT_NAME_TAKEN"
    );

    assert_eq!(keys["Restart"], "on-failure");
    assert_eq!(keys["TimeoutStopSec"], "5");
    assert_eq!(keys["PartOf"], "graphical-session.target");
    assert_eq!(keys["After"], "graphical-session.target");
    assert_eq!(keys["WantedBy"], "graphical-session.target");
}

/// cabbie's unit is held to cabbie by the doctor's tests
/// (crates/cabbie/src/doctor/checks/unit); here only to where the installer
/// puts the binary.
#[test]
fn the_cabbie_unit_starts_the_installed_binary() {
    assert_eq!(
        unit_keys("cabbie.service")["ExecStart"],
        format!("{CABBIE_EXE} serve")
    );
    assert!(asset("cabbie.service").contains(&format!("# Installed to {CABBIE_UNIT} ")));
}

/// The dock host (extension/src/dock/program.ts) starts the dock from one
/// fixed path; it must be where the installer puts it.
#[test]
fn the_dock_host_starts_the_installed_dock() {
    let program = fs::read_to_string(repo_root().join("extension/src/dock/program.ts")).unwrap();
    let paths: Vec<&str> = program
        .lines()
        .filter_map(|l| l.strip_prefix("export const PROGRAM_PATH = '"))
        .filter_map(|rest| rest.strip_suffix("';"))
        .collect();
    assert_eq!(
        paths,
        [EFNY_DOCK_EXE],
        "dock/program.ts declares PROGRAM_PATH once"
    );
    assert_eq!(paths_block()["EFNY_DOCK_EXE"], EFNY_DOCK_EXE);
}

/// The menu bar host (extension/src/menubar/program.ts) starts the menu bar
/// from one fixed path; it must be where the installer puts it.
#[test]
fn the_menubar_host_starts_the_installed_menubar() {
    let program = fs::read_to_string(repo_root().join("extension/src/menubar/program.ts")).unwrap();
    let paths: Vec<&str> = program
        .lines()
        .filter_map(|l| l.strip_prefix("export const PROGRAM_PATH = '"))
        .filter_map(|rest| rest.strip_suffix("';"))
        .collect();
    assert_eq!(
        paths,
        [EFNY_MENUBAR_EXE],
        "menubar/program.ts declares PROGRAM_PATH once"
    );
    assert_eq!(paths_block()["EFNY_MENUBAR_EXE"], EFNY_MENUBAR_EXE);
}

/// The settings desktop entry executes the installed efny-settings binary.
#[test]
fn the_settings_desktop_entry_runs_the_installed_settings_app() {
    let keys = unit_keys("org.escapefromny.Settings.desktop");
    assert_eq!(keys["Exec"], EFNY_SETTINGS_EXE);
    assert_eq!(keys["Icon"], "org.escapefromny.Settings");
    assert_eq!(keys["StartupWMClass"], "org.escapefromny.Settings");
    assert_eq!(paths_block()["EFNY_SETTINGS_EXE"], EFNY_SETTINGS_EXE);
    assert_eq!(paths_block()["SETTINGS_DESKTOP"], SETTINGS_DESKTOP);
    assert_eq!(paths_block()["SETTINGS_ICONS"], SETTINGS_ICONS);
}

/// The menu bar's skull menu (crates/menubar/src/system.rs) launches
/// efny-settings from one fixed path; it must be where the installer puts it.
#[test]
fn the_menubar_skull_menu_runs_the_installed_settings_app() {
    let system = fs::read_to_string(repo_root().join("crates/menubar/src/system.rs")).unwrap();
    let paths: Vec<&str> = system
        .lines()
        .filter_map(|l| l.strip_prefix("pub const EFNY_SETTINGS_EXE: &str = \""))
        .filter_map(|rest| rest.strip_suffix("\";"))
        .collect();
    assert_eq!(
        paths,
        [EFNY_SETTINGS_EXE],
        "menubar/src/system.rs declares EFNY_SETTINGS_EXE once"
    );
    assert_eq!(paths_block()["EFNY_SETTINGS_EXE"], EFNY_SETTINGS_EXE);
}
