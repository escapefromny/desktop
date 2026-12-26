//! `snake dump <app> --frame` as a process: the bar resolution step 4
//! builds from the fixture app's files, with each item's sources, and no
//! bus connection (the session bus address points nowhere).

mod harvest_support;

use std::path::Path;
use std::process::{Command, Output};

fn snake(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_snake"))
        .args(args)
        .env_clear()
        .env("HOME", root.join("home"))
        .env("XDG_DATA_HOME", root.join("home/.local/share"))
        .env("XDG_DATA_DIRS", root.join("share"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("PATH", root.join("bin"))
        .env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", root.join("no-bus").display()))
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn frame_dump_places_the_harvested_menu_with_its_sources() {
    let dir = tempfile::tempdir().unwrap();
    harvest_support::write_app(dir.path());
    let out = snake(dir.path(), &["dump", "com.example.App", "--frame", "--no-cache"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let stdout = text(&out.stdout);
    assert!(stdout.starts_with("Frame for \"Example\""), "{stdout}");
    // The plan order: the app's menu first, the standard File menu after.
    let app = stdout.find("Example [k:").expect("app menu");
    let file = stdout.find("\nFile [k:").expect("File menu");
    assert!(app < file, "{stdout}");
    // The harvested win.open is placed in File: exported first, then
    // AT-SPI, then its keys written as the extension parses them.
    let open = "  Open…  [<Primary>o]  <- exported win.open, atspi win.open, keys <Primary>o  (harvest ";
    let line = stdout[file..].lines().find(|l| l.starts_with(open)).unwrap_or_else(|| panic!("{stdout}"));
    // With where it came from (review FX-5): the resource in the app's
    // binary, and that binary by its build id.
    let bin = dir.path().join("bin/exampleapp");
    assert!(line.starts_with(&format!("{open}{} [.gresource", bin.display())), "{line}");
    assert!(line.contains(".ui (app "), "{line}");
    assert!(line.ends_with(&format!("(app {}, build-id abcdef01))", bin.display())), "{line}");
    // Print, known to the app but not in its menu, from the layout table.
    // Its standard key is a fallback source, not the app's accelerator, so
    // it is not shown while the action runs the item (R2-1).
    assert!(stdout.contains("  Print…  <- atspi win.print, keys <Primary>p  (layout:atspi)\n"), "{stdout}");
    assert!(!dir.path().join("no-bus").exists());
    assert!(!dir.path().join("cache").exists(), "--no-cache writes nothing");
}

/// `--json`: the frame as snake sends it, each menu's items in wire form.
#[test]
fn frame_dump_as_json_is_the_wire_form() {
    let dir = tempfile::tempdir().unwrap();
    harvest_support::write_app(dir.path());
    let list = dir.path().join("live.txt");
    std::fs::write(&list, "win.open\n").unwrap();
    let out = snake(dir.path(), &["dump", "com.example.App", "--frame", "--json", "--no-cache", "--atspi", list.to_str().unwrap()]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["app"], "Example");
    assert_eq!(v["accelerator_table"], "none for build-id abcdef01");
    let menus = v["menus"].as_array().unwrap();
    let keys: Vec<&str> = menus.iter().map(|m| m["key"].as_str().unwrap()).collect();
    assert_eq!(keys.first(), Some(&"app"));
    let file = menus.iter().find(|m| m["key"] == "file").expect("File");
    assert_eq!(file["label"], "File");
    let open = file["items"].as_array().unwrap().iter().find(|i| i["label"] == "Open…").expect("Open…");
    assert_eq!(open["accel"], "<Primary>o");
    assert_eq!(open["type"], "item");
    // Print's AT-SPI action is not in the list: disabled, as on the bar.
    let print = file["items"].as_array().unwrap().iter().find(|i| i["label"] == "Print…").expect("Print…");
    assert_eq!(print["enabled"], false, "{print}");
    // The App menu's tail is the shell's builtins.
    let app: Vec<String> = menus[0]["items"].as_array().unwrap().iter().filter_map(|i| i["builtin"].as_str().map(String::from)).collect();
    assert_eq!(app, ["hide-app", "hide-others", "show-all", "app-extension", "quit-app"]);
}

#[test]
fn frame_dump_reports_failures() {
    let dir = tempfile::tempdir().unwrap();
    harvest_support::write_app(dir.path());
    let missing = snake(dir.path(), &["dump", "com.example.Missing", "--frame"]);
    assert_eq!(missing.status.code(), Some(1));
    let usage = snake(dir.path(), &["dump", "--frame"]);
    assert_eq!(usage.status.code(), Some(2));
    assert!(text(&usage.stderr).contains("--frame"), "{}", text(&usage.stderr));
}

/// `--atspi <file>`: the window's AT-SPI actions as a headless run reads
/// them. L1 places from them as on focus; an AT-SPI source the list lacks
/// is marked absent (the item shows disabled).
#[test]
fn frame_dump_with_a_live_action_list() {
    let dir = tempfile::tempdir().unwrap();
    harvest_support::write_app(dir.path());
    let list = dir.path().join("live.txt");
    std::fs::write(&list, "win.open\n  window.close\twin.open\n").unwrap();
    let out = snake(dir.path(), &["dump", "com.example.App", "--frame", "--no-cache", "--atspi", list.to_str().unwrap()]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let stdout = text(&out.stdout);
    assert!(stdout.starts_with("Frame for \"Example\" (step 4, from the app's files and 2 AT-SPI actions given)\n"), "{stdout}");
    assert!(stdout.contains("<- exported win.open, atspi win.open, keys <Primary>o  (harvest "), "{stdout}");
    assert!(stdout.contains("  Print…  <- atspi win.print (absent), keys <Primary>p  (layout:atspi)\n"), "{stdout}");
    // window.close, listed, now holds Close Window's place.
    assert!(stdout.contains("  Close Window  <- atspi window.close, keys <Primary>w  (layout:atspi)\n"), "{stdout}");
    // A file that cannot be read fails the dump; the option needs --frame.
    let missing = snake(dir.path(), &["dump", "com.example.App", "--frame", "--atspi", "/nonexistent/list"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(text(&missing.stderr).contains("--atspi: "), "{}", text(&missing.stderr));
    let plain = snake(dir.path(), &["dump", "com.example.App", "--atspi", list.to_str().unwrap()]);
    assert_eq!(plain.status.code(), Some(2));
    assert!(text(&plain.stderr).contains("--atspi needs --frame"), "{}", text(&plain.stderr));
}

/// The dump names the app as the bar does (B1-15): `names.json`, else the
/// desktop Name localized for the locale, else from the id.
#[test]
fn frame_dump_names_the_app_as_the_bar_does() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    harvest_support::write_app(root);
    let body = "[Desktop Entry]\nName=Example\nName[de]=Beispiel\nExec=env FOO=1 exampleapp --new-window %U\nType=Application\n";
    harvest_support::write_desktop(root, "com.example.App", body);
    let shipped = root.join("shipped");
    let name = |env: &[(&str, &std::ffi::OsStr)]| {
        let out = Command::new(env!("CARGO_BIN_EXE_snake"))
            .args(["dump", "com.example.App", "--frame", "--json", "--no-cache"])
            .env_clear()
            .env("HOME", root.join("home"))
            .env("XDG_DATA_DIRS", root.join("share"))
            .env("PATH", root.join("bin"))
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}", root.join("no-bus").display()),
            )
            .env("SNAKE_SHIPPED_MENUS_DIR", &shipped)
            .envs(env.iter().copied())
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", text(&out.stderr));
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        v["app"].as_str().unwrap().to_string()
    };
    assert_eq!(name(&[]), "Example");
    assert_eq!(name(&[("LANG", "de_DE.UTF-8".as_ref())]), "Beispiel");
    std::fs::create_dir_all(&shipped).unwrap();
    std::fs::write(
        shipped.join("names.json"),
        r#"{"com.example.App": "Shipped"}"#,
    )
    .unwrap();
    assert_eq!(name(&[("LANG", "de_DE.UTF-8".as_ref())]), "Shipped");
}
