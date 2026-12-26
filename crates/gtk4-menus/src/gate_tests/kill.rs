use super::*;

#[test]
fn an_ordinary_app_runs() {
    assert_eq!(run(&[HOME], &[], Some(&app())), Decision::Run);
}

#[test]
fn an_unknown_executable_runs() {
    let me = id(
        "/opt/thing/bin/whatever",
        &["/opt/thing/bin/whatever", "--flag"],
    );
    assert_eq!(run(&[HOME], &[], Some(&me)), Decision::Run);
}

#[test]
fn kill_switch_env_zero_disables() {
    assert_eq!(
        run(&[HOME, ("EFNY_GTK4_MENUS", "0")], &[], Some(&app())),
        Decision::KillSwitchEnv
    );
}

#[test]
fn kill_switch_env_wins_over_everything_even_without_identity() {
    assert_eq!(
        run(&[("EFNY_GTK4_MENUS", "0")], &[], None),
        Decision::KillSwitchEnv
    );
}

#[test]
fn kill_switch_env_other_values_do_not_disable() {
    for v in ["1", "", "00", " 0", "0 ", "false", "no"] {
        assert_eq!(
            run(&[HOME, ("EFNY_GTK4_MENUS", v)], &[], Some(&app())),
            Decision::Run,
            "value {v:?}"
        );
    }
}

#[test]
fn kill_switch_file_under_home_config_by_default() {
    let f = "/home/u/.config/escapefromny/gtk4-menus.disabled";
    assert_eq!(
        run(&[HOME], &[f], Some(&app())),
        Decision::KillSwitchFile(PathBuf::from(f))
    );
}

#[test]
fn kill_switch_file_under_xdg_config_home() {
    let f = "/x/cfg/escapefromny/gtk4-menus.disabled";
    let env = [HOME, ("XDG_CONFIG_HOME", "/x/cfg")];
    assert_eq!(
        run(&env, &[f], Some(&app())),
        Decision::KillSwitchFile(PathBuf::from(f))
    );
    // With XDG_CONFIG_HOME set, the ~/.config file is not the switch.
    let home_file = "/home/u/.config/escapefromny/gtk4-menus.disabled";
    assert_eq!(run(&env, &[home_file], Some(&app())), Decision::Run);
}

#[test]
fn relative_or_empty_xdg_config_home_falls_back_to_home() {
    let f = "/home/u/.config/escapefromny/gtk4-menus.disabled";
    for xdg in ["", "relative/cfg"] {
        let env = [HOME, ("XDG_CONFIG_HOME", xdg)];
        assert_eq!(
            run(&env, &[f], Some(&app())),
            Decision::KillSwitchFile(PathBuf::from(f)),
            "XDG_CONFIG_HOME={xdg:?}"
        );
    }
}

#[test]
fn kill_file_paths() {
    assert_eq!(kill_file(None, None), None);
    assert_eq!(kill_file(None, Some("rel".into())), None);
    assert_eq!(kill_file(Some("".into()), None), None);
    assert_eq!(
        kill_file(Some("/c".into()), None),
        Some(PathBuf::from("/c/escapefromny/gtk4-menus.disabled"))
    );
    assert_eq!(
        kill_file(None, Some("/h".into())),
        Some(PathBuf::from("/h/.config/escapefromny/gtk4-menus.disabled"))
    );
}

#[test]
fn no_home_no_file_check_but_env_and_denylist_still_apply() {
    assert_eq!(run(&[], &[], Some(&app())), Decision::Run);
    let shell = id("/usr/bin/gnome-shell", &["/usr/bin/gnome-shell"]);
    assert!(matches!(
        run(&[], &[], Some(&shell)),
        Decision::Denied { .. }
    ));
}

#[test]
fn unreadable_identity_denies() {
    assert_eq!(run(&[HOME], &[], None), Decision::NoIdentity);
}

#[test]
fn cmdline_parsing() {
    assert_eq!(parse_cmdline(b""), Vec::<String>::new());
    assert_eq!(parse_cmdline(b"\0"), vec![String::new()]);
    assert_eq!(parse_cmdline(b"a\0"), vec!["a"]);
    assert_eq!(parse_cmdline(b"a\0b c\0\0d\0"), vec!["a", "b c", "", "d"]);
    // A process that rewrote its title may lack the final NUL.
    assert_eq!(parse_cmdline(b"a\0b"), vec!["a", "b"]);
}

/// A fresh directory under the system temp dir, removed when dropped (also
/// when the test using it fails).
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("gtk4-menus-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_temp_dir_is_removed_on_drop_and_on_a_panic() {
    let kept = TempDir::new("tmp-ok");
    std::fs::write(kept.0.join("f"), b"x").unwrap();
    let path = kept.0.clone();
    drop(kept);
    assert!(!path.exists(), "removed on drop");
    let path = std::panic::catch_unwind(|| {
        let t = TempDir::new("tmp-panic");
        std::fs::write(t.0.join("f"), b"x").unwrap();
        std::panic::panic_any(t.0.clone());
    })
    .unwrap_err()
    .downcast::<PathBuf>()
    .unwrap();
    assert!(
        !path.exists(),
        "removed while unwinding: {}",
        path.display()
    );
}

#[test]
fn identity_from_a_procfs_like_dir() {
    let tmp = TempDir::new("gate");
    let dir = &tmp.0;
    // Nothing there: unreadable.
    assert_eq!(identity_from(dir), None);
    std::os::unix::fs::symlink("/usr/bin/gnome-shell", dir.join("exe")).unwrap();
    assert_eq!(identity_from(dir), None, "cmdline missing");
    std::fs::write(dir.join("cmdline"), b"").unwrap();
    assert_eq!(identity_from(dir), None, "empty cmdline");
    std::fs::write(
        dir.join("cmdline"),
        b"/usr/bin/gnome-shell\0--mode=ubuntu\0",
    )
    .unwrap();
    assert_eq!(
        identity_from(dir),
        Some(id(
            "/usr/bin/gnome-shell",
            &["/usr/bin/gnome-shell", "--mode=ubuntu"]
        ))
    );
}

#[test]
fn this_test_process_has_a_readable_identity() {
    let me = read_identity().expect("/proc/self readable");
    assert!(me.exe.is_absolute());
    assert!(!me.argv.is_empty());
}
