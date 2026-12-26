//! A GIO-only process (`gio info /`) with the module: it loads, finds no
//! GTK 4, installs nothing but the one-time startup look, and the command's
//! output and status are those of a run without the module. No display and
//! no bus (`env -i`, local VFS), but ignored like the other integration
//! tests because it needs the built module and the `gio` tool. Run:
//!
//!   cargo build -p gtk4-menus && \
//!   cargo test -p gtk4-menus --test gio_only -- --ignored

mod support;

use std::process::Command;

fn gio_info(
    home: &std::path::Path,
    module: Option<(&std::path::Path, &std::path::Path)>,
) -> (bool, String) {
    let mut cmd = Command::new("timeout");
    cmd.args(["20", "gio", "info", "/"])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", home)
        .env("GIO_USE_VFS", "local")
        .env("LANG", "C.UTF-8");
    if let Some((dir, log)) = module {
        cmd.env("GIO_EXTRA_MODULES", dir)
            .env("EFNY_GTK4_MENUS_LOG", log);
    }
    let out = cmd.output().expect("gio");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr),
    )
}

#[test]
#[ignore = "needs the built module and `gio`; see the file's doc comment for the command"]
fn gio_info_is_inert() {
    let dir = support::scratch().join("gm-gio");
    let _ = std::fs::remove_dir_all(&dir);
    let module_dir = dir.join("mod");
    std::fs::create_dir_all(&module_dir).unwrap();
    std::fs::copy(support::module_so(), module_dir.join("libefnygtk4menus.so")).unwrap();
    let log = dir.join("gio.module.log");

    let without = gio_info(&dir, None);
    let with = gio_info(&dir, Some((&module_dir, &log)));
    assert!(without.0 && with.0, "{with:?}");
    assert_eq!(with.1, without.1, "same output with and without the module");
    let log = support::read(&log);
    let lines: Vec<&str> = log.lines().collect();
    assert!(
        lines[0].contains("gtk4-menus") && lines[0].contains("loaded (exe /usr/bin/gio)"),
        "{log}"
    );
    assert!(
        log.contains("no GTK 4 yet: looking again at GApplication startup"),
        "{log}"
    );
    for word in ["hooked", "menubar", "window-added", "proxy", "PANIC"] {
        assert!(!log.contains(word), "{word} in {log}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
