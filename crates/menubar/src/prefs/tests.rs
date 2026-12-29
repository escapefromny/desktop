use std::time::{Duration, Instant};

use super::*;

#[test]
fn bar_fill_clamps_and_rounds_alpha() {
    assert_eq!(bar_fill(0), 0x0000_0000);
    assert_eq!(bar_fill(25), 0x0000_0040);
    assert_eq!(bar_fill(50), 0x0000_0080);
    assert_eq!(bar_fill(75), 0x0000_00BF);
    assert_eq!(bar_fill(100), 0x0000_00FF);
    assert_eq!(bar_fill(150), 0x0000_00FF);
    assert_eq!(bar_fill(u8::MAX), 0x0000_00FF);
}

#[test]
fn opacity_parses_and_clamps_with_default_fallback() {
    assert_eq!(parse_opacity("0"), 0);
    assert_eq!(parse_opacity("100\n"), 100);
    assert_eq!(parse_opacity("int32 42"), 42);
    assert_eq!(parse_opacity("-10"), 0);
    assert_eq!(parse_opacity("140"), 100);
    assert_eq!(parse_opacity(""), 100);
    assert_eq!(parse_opacity("not-a-number"), 100);
}

#[test]
fn hidden_icons_parses_gvariant_arrays_and_ignores_unknowns() {
    assert!(parse_hidden_icons("").is_empty());
    assert!(parse_hidden_icons("@as []").is_empty());
    assert!(parse_hidden_icons("[]").is_empty());
    assert!(parse_hidden_icons("['battery'").is_empty());
    let all = parse_hidden_icons("['battery', 'volume', 'wifi', 'bluetooth', 'tray']");
    assert_eq!(
        all,
        BTreeSet::from([StatusIcon::Battery, StatusIcon::Volume, StatusIcon::Wifi, StatusIcon::Bluetooth, StatusIcon::Tray])
    );
    let mixed = parse_hidden_icons(r#"["wifi", 'unknown,icon', "tray"]"#);
    assert_eq!(mixed, BTreeSet::from([StatusIcon::Wifi, StatusIcon::Tray]));
}

#[test]
fn prefs_from_reads_keys_and_falls_back_to_defaults() {
    let prefs = Prefs::from(|key| match key {
        OPACITY_KEY => Some("60".into()),
        HIDDEN_ICONS_KEY => Some("['battery', 'bluetooth']".into()),
        LOGO_KEY => Some("'/home/alice/logo.png'\n".into()),
        _ => None,
    });
    assert_eq!(prefs.opacity, 60);
    assert_eq!(prefs.logo.as_deref(), Some(Path::new("/home/alice/logo.png")));
    assert_eq!(prefs.bar_fill(), bar_fill(60));
    assert!(prefs.is_hidden(StatusIcon::Battery));
    assert!(prefs.is_hidden(StatusIcon::Bluetooth));
    assert!(!prefs.is_hidden(StatusIcon::Wifi));

    assert_eq!(Prefs::from(|_| None), Prefs::default());
    assert_eq!(Prefs::read_from(Path::new("/no/such/schema/dir")), Prefs::default());
}

#[test]
fn logo_parses_a_path_and_empty_is_none() {
    assert_eq!(parse_logo("''"), None);
    assert_eq!(parse_logo(""), None);
    assert_eq!(parse_logo("'/a b/c, d.svg'"), Some("/a b/c, d.svg".into()));
    assert_eq!(parse_logo(r#""/it's/me.svg""#), Some("/it's/me.svg".into()));
}

#[test]
fn schemas_dir_resolves_home_and_xdg_data_home() {
    let home = OsStr::new("/home/alice");
    assert_eq!(
        schemas_dir_from(None, Some(home)).unwrap(),
        PathBuf::from("/home/alice/.local/share/gnome-shell/extensions/snake@escapefromny/schemas")
    );
    assert_eq!(
        schemas_dir_from(Some(OsStr::new("/tmp/xdg")), Some(home)).unwrap(),
        PathBuf::from("/tmp/xdg/gnome-shell/extensions/snake@escapefromny/schemas")
    );
    assert_eq!(schemas_dir_from(None, None), None);
}

#[test]
fn monitor_line_filter_matches_only_menubar_keys() {
    assert!(relevant_monitor_line("menubar-opacity: 75\n"));
    assert!(relevant_monitor_line("menubar-hidden-icons: ['tray']\n"));
    assert!(relevant_monitor_line("menubar-logo: '/a.png'\n"));
    assert!(!relevant_monitor_line("dock-recent-apps: ['a.desktop']\n"));
    assert!(!relevant_monitor_line(""));
}

#[test]
fn watch_kills_and_reaps_child_on_drop() {
    let (tx, rx) = async_channel::unbounded();
    let mut cmd = Command::new("sh");
    cmd.args(["-c", "printf 'dock-enabled: true\\nmenubar-opacity: 50\\n'; exec sleep 30"]);
    let watch = watch_command(cmd, move |line| {
        if relevant_monitor_line(line) {
            return tx.send_blocking(line.trim().to_string()).is_ok();
        }
        true
    })
    .unwrap();
    let seen = rx.recv_blocking().unwrap();
    assert_eq!(seen, "menubar-opacity: 50");
    let start = Instant::now();
    drop(watch);
    assert!(start.elapsed() < Duration::from_secs(2), "drop must kill child instead of waiting for sleep");
}

#[test]
fn watch_stops_and_reaps_child_when_callback_returns_false() {
    let (tx, rx) = async_channel::unbounded();
    let mut cmd = Command::new("sh");
    cmd.args(["-c", "printf 'menubar-opacity: 25\\n'; exec sleep 30"]);
    let watch = watch_command(cmd, move |line| {
        let _ = tx.send_blocking(line.trim().to_string());
        false
    })
    .unwrap();
    assert_eq!(rx.recv_blocking().unwrap(), "menubar-opacity: 25");
    let deadline = Instant::now() + Duration::from_secs(2);
    while watch.child.lock().unwrap().is_some() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(watch.child.lock().unwrap().is_none(), "reader thread must reap child on early stop");
}
