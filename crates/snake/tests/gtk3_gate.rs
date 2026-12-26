//! R4-3 (B1-14) with a real snake and a fake AT-SPI app on private buses
//! (`a11y_fake`): G1's GTK3 menu reader runs on focus unless the app's
//! harvest, ready at focus, shows its binary links GTK 4 and not GTK 3.
//! It runs as before for a GTK 3 binary, one linking both, one linking
//! neither, an app with no harvest, and one whose harvest is not ready.
//! A1's read runs for every one of them, and a GTK 4 window's menus
//! opened later read no GTK3 menu either.

mod a11y_fake;
mod bus_support;
mod harvest_support;

use std::path::Path;
use std::time::{Duration, Instant};

use a11y_fake::slow_harvest::SlowHarvest;
use a11y_fake::*;
use harvest_support::{write_exe, ElfBuilder, GResourceBuilder};

/// A main menu, so a harvest that is ready gives step 4.
const UI: &str = r#"<?xml version="1.0"?><interface><menu id="primary_menu"><section>
  <item><attribute name="label">_Ping</attribute><attribute name="action">win.ping</attribute></item>
</section></menu></interface>"#;

/// Installs app `app_id` under snake's `home`: a desktop file naming a
/// binary that links `needed` and holds the main menu.
fn install(home: &Path, app_id: &str, needed: &[&str]) {
    let bundle = GResourceBuilder::new()
        .file("/org/example/Gate/window.ui", UI.as_bytes())
        .build();
    let mut elf = ElfBuilder::new()
        .section(".text", &[0; 4])
        .section(".gresource.gate", &bundle);
    for n in needed {
        elf = elf.needed(n);
    }
    let exe = home.join("bin").join(app_id);
    write_exe(&exe, &elf.build());
    let apps = home.join(".local/share/applications");
    std::fs::create_dir_all(&apps).unwrap();
    let desktop = format!(
        "[Desktop Entry]\nType=Application\nName=Gate\nExec={}\n",
        exe.display()
    );
    std::fs::write(apps.join(format!("{app_id}.desktop")), desktop).unwrap();
}

/// Focuses window 1 as `app_id` and waits for the focus's AT-SPI reads to
/// land (each focus that reads logs one "[late] the AT-SPI reads" line).
/// Whether G1 read the window for it.
fn g1_reads_on_focus(w: &World, app_id: &str) -> bool {
    let (landed, read) = (w.logged("[late] the AT-SPI reads"), w.logged("[gtk3] read"));
    w.focus(app_id, 1);
    let started = Instant::now();
    while w.logged("[late] the AT-SPI reads") == landed {
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "the reads never landed\n{}",
            w.log()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    w.logged("[gtk3] read") > read
}

#[test]
fn the_gtk3_reader_runs_unless_the_binary_is_gtk_4_only() {
    let w = World::start("g14", &["Doc"], &[]);
    w.frame(1).list(&["win.ping"]);
    let home = w.session.home();
    install(
        &home,
        "org.example.Gtk4",
        &["libgtk-4.so.1", "libadwaita-1.so.0"],
    );
    install(&home, "org.example.Gtk3", &["libgtk-3.so.0"]);
    install(
        &home,
        "org.example.Both",
        &["libgtk-3.so.0", "libgtk-4.so.1"],
    );
    install(&home, "org.example.Neither", &["libc.so.6"]);

    assert!(!g1_reads_on_focus(&w, "org.example.Gtk4"), "{}", w.log());
    assert!(
        w.log()
            .contains("[gtk3] not read: the binary links GTK 4 and not GTK 3"),
        "{}",
        w.log()
    );
    // A1 read it: its walk, and Ping offered live. The main menu's
    // untitled section (no role, no vote) is placed in View (F2).
    assert_eq!(w.logged("[atspi] walked"), 1, "{}", w.log());
    let ping = entry(&w.open("k:view"), "Ping").clone();
    assert_eq!(
        (ping["id"].as_str(), ping["enabled"].as_bool()),
        (Some("a:win.ping"), Some(true)),
        "{ping}\n{}",
        w.log()
    );
    assert_eq!(w.logged("[gtk3]"), 1, "a menu open read G1\n{}", w.log());
    // Every focus decides again: still skipped on the next one.
    assert!(
        g1_reads_on_focus(&w, "org.example.Other"),
        "no harvest\n{}",
        w.log()
    );
    assert!(!g1_reads_on_focus(&w, "org.example.Gtk4"), "{}", w.log());

    for app in [
        "org.example.Gtk3",
        "org.example.Both",
        "org.example.Neither",
    ] {
        assert!(g1_reads_on_focus(&w, app), "{app}\n{}", w.log());
    }
}

#[test]
fn the_gtk3_reader_runs_while_the_harvest_is_not_ready() {
    let w = World::start("g14s", &["Doc"], &[]);
    let slow = SlowHarvest::install(&w.session.home(), "org.example.SlowGate");
    assert!(g1_reads_on_focus(&w, "org.example.SlowGate"), "{}", w.log());
    assert!(w.log().contains("not ready: step 5 for now"), "{}", w.log());
    slow.release();
}
