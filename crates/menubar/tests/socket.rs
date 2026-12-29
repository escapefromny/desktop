//! The Wayland connection the shell hands the bar is the bar's alone. A
//! program the bar starts that had it too would hold it open after the shell
//! killed the bar, whose window would then stay on the screen.
mod common;

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use common::Bus;

/// `gsettings` for the bar: says on `monitor` whether it was given file 3.
const GSETTINGS: &str = r#"#!/bin/sh
case "$*" in
*monitor*)
    if [ -e "/proc/$$/fd/3" ]; then echo leaked; else echo private; fi > "$SAID.new"
    mv "$SAID.new" "$SAID"
    ;;
esac
"#;

#[test]
fn what_the_bar_starts_does_not_get_its_wayland_connection() {
    let bus = Bus::new();
    let home = tempfile::tempdir().unwrap();
    let bin = home.path().join("bin");
    let schemas = home.path().join("data/gnome-shell/extensions/snake@escapefromny/schemas");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&schemas).unwrap();
    fs::write(schemas.join("gschemas.compiled"), "").unwrap();
    fs::write(bin.join("gsettings"), GSETTINGS).unwrap();
    fs::set_permissions(bin.join("gsettings"), fs::Permissions::from_mode(0o755)).unwrap();
    let said = home.path().join("said");

    // File 3 is no compositor, but the bar cannot tell before it connects,
    // which it does after it has started everything else.
    let mut bar = Command::new("sh")
        .args(["-c", r#"exec 3<>"$HOME/socket"; exec "$0" --hosted"#, env!("CARGO_BIN_EXE_efny-menubar")])
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("HOME", home.path())
        .env("XDG_DATA_HOME", home.path().join("data"))
        .env("XDG_RUNTIME_DIR", home.path())
        .env("DBUS_SESSION_BUS_ADDRESS", &bus.1)
        .env("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/nonexistent")
        .env("SAID", &said)
        .env("WAYLAND_SOCKET", "3")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let hello = format!(
        "{{\"type\":\"hello\",\"version\":{}}}\n{{\"type\":\"screen\",\"width\":1280,\"height\":800}}\n",
        efny_menubar::host::VERSION
    );
    let mut stdin = bar.stdin.take().unwrap();
    stdin.write_all(hello.as_bytes()).unwrap();

    let end = Instant::now() + Duration::from_secs(20);
    while !said.exists() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = bar.kill();
    let _ = bar.wait();
    drop(stdin);
    assert_eq!(fs::read_to_string(&said).expect("the bar watches its settings").trim(), "private");
}
