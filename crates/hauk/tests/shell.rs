//! Hauk in a real GNOME Shell: a headless one in a session of its own, with
//! snake, and an app that speaks the protocol (session.py, app.py). Needs
//! gnome-shell, python3-gi and GTK 4, and snake and hauk built, so only on
//! request:
//!
//! ```sh
//! cargo build -p hauk -p escapefromny
//! cargo test -p hauk --test shell -- --ignored --test-threads 1
//! ```

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where cargo put snake and the module: the newest of each.
fn built(name: &str) -> PathBuf {
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/debug")
        .join(name);
    target
        .canonicalize()
        .unwrap_or_else(|e| panic!("{}: {e}; build it first", target.display()))
}

fn session(name: &str, panic: Option<&str>) {
    let dir = std::env::temp_dir().join(format!("hauk-shell-{name}-{}", std::process::id()));
    let sub = |s: &str| {
        let d = dir.join(s);
        fs::create_dir_all(&d).unwrap();
        d
    };
    let (home, run, lib) = (sub("home"), sub("run"), sub("lib"));
    fs::set_permissions(&run, fs::Permissions::from_mode(0o700)).unwrap();
    fs::copy(built("libhauk.so"), lib.join("libhauk.so")).unwrap();
    let mut command = Command::new("timeout");
    command
        .args(["150", "dbus-run-session", "--", "python3"])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/session.py"))
        .args([&lib, &built("snake"), &dir])
        .env_clear()
        .envs([
            ("PATH", "/usr/bin:/bin"),
            ("LANG", "C.UTF-8"),
            ("XDG_CURRENT_DESKTOP", "GNOME"),
        ])
        .env("HOME", &home)
        .env("XDG_RUNTIME_DIR", &run);
    if let Some(panic) = panic {
        command.env("EFNY_HAUK_PANIC", panic);
    }
    let out = command.output().unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    for mount in ["doc", "gvfs"] {
        let _ = Command::new("fusermount3")
            .arg("-uzq")
            .arg(run.join(mount))
            .status();
    }
    let log = fs::read_to_string(dir.join("shell.log")).unwrap_or_default();
    let ours: Vec<_> = log
        .lines()
        .filter(|l| l.contains("hauk") || l.contains("anic"))
        .collect();
    assert!(
        text.contains("all well"),
        "{name}, kept in {}\n{text}\n{}",
        dir.display(),
        ours.join("\n")
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "runs a GNOME Shell"]
fn tells_snake_of_the_menus_apps_have() {
    session("works", None);
}

#[test]
#[ignore = "runs a GNOME Shell"]
fn the_shell_outlives_a_panic_in_every_callback() {
    for name in [
        "load",
        "bind",
        "create",
        "set-address",
        "release",
        "surface-gone",
        "appmenu-gone",
        "window-created",
        "windows-there",
        "bus",
        "snake-there",
        "snake-gone",
        "went-well",
    ] {
        session(name, Some(name));
    }
}
