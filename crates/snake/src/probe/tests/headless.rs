//! The probe end to end on an installed app, in the headless harness.
//! Opt-in (never in the default run): `SNAKE_HEADLESS_TESTS=1 cargo test
//! --bin snake probe -- --ignored`. Skips with a message when gnome-shell
//! or the app is not installed.

use std::path::{Path, PathBuf};

use super::super::*;
use crate::config::accels::load;
use crate::harvest::HarvestEnv;

/// An installed libadwaita app whose dialog names actions (r7: Files
/// sets its New Window, Close, Undo, Preferences… keys at runtime).
const APP: &str = "org.gnome.Nautilus";

fn probe(out: &Path) -> (i32, String, String) {
    let args = vec![APP.to_string(), "--out".into(), out.display().to_string()];
    let env = HarvestEnv {
        cache_dir: None,
        ..HarvestEnv::from_env()
    };
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let code = run(&args, env, &mut o, &mut e);
    (
        code,
        String::from_utf8_lossy(&o).into_owned(),
        String::from_utf8_lossy(&e).into_owned(),
    )
}

#[test]
#[ignore = "headless: SNAKE_HEADLESS_TESTS=1, runs an installed app under a private gnome-shell"]
fn probes_an_installed_app_into_a_table_that_loads() {
    if std::env::var("SNAKE_HEADLESS_TESTS").as_deref() != Ok("1") {
        eprintln!("skipped: set SNAKE_HEADLESS_TESTS=1");
        return;
    }
    for need in [
        "/usr/bin/gnome-shell",
        "/usr/libexec/at-spi-bus-launcher",
        "/usr/bin/dbus-daemon",
    ] {
        if !Path::new(need).exists() {
            eprintln!("skipped: {need} is not installed");
            return;
        }
    }
    let env = HarvestEnv::from_env();
    let dirs = crate::harvest::desktop::application_dirs(&env.data_dirs);
    if crate::harvest::desktop::find(APP, &dirs).is_none() {
        eprintln!("skipped: {APP} is not installed");
        return;
    }
    let base = std::env::var("SNAKE_HARNESS_TMP").unwrap_or_else(|_| "/tmp".into());
    let dir = tempfile::Builder::new()
        .prefix("efny-probe-")
        .tempdir_in(base)
        .unwrap();
    let (code, out, err) = probe(dir.path());
    assert_eq!(code, 0, "{out}\n{err}");
    let path: PathBuf = dir.path().join(format!("{APP}.json"));
    let table = load(&path).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(table.app_id, APP);
    assert_eq!(table.builds.len(), 1);
    let b = &table.builds[0];
    assert!(out.contains(&format!("build-id {}", b.build_id)), "{out}");
    assert_eq!(b.tool, TOOL);
    let key = |action: &str| {
        b.accels
            .iter()
            .find(|e| e.action == action)
            .map(|e| e.accel.as_str())
    };
    // r7 section 3, "Live".
    assert_eq!(key("win.close-current-view"), Some("<Primary>w"));
    assert_eq!(key("app.preferences"), Some("<Primary>comma"));
    assert_eq!(key("win.undo"), Some("<Primary>z"));
    assert_eq!(key("win.redo"), Some("<Primary><Shift>z"));
    assert!(out.contains("teardown clean"), "{out}");
    // Probing again gives the same bytes (the same day).
    let first = std::fs::read_to_string(&path).unwrap();
    let (code, out, err) = probe(dir.path());
    assert_eq!(code, 0, "{out}\n{err}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
}
