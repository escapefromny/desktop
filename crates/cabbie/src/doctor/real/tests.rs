use super::*;

/// A fresh directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("cabbie-doctor-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn allows_only_read_only_queries() {
    let allowed: &[(&str, &[&str])] = &[
        ("gsettings", &["get", "org.gnome.mutter", "overlay-key"]),
        ("gnome-extensions", &["info", "snake@escapefromny"]),
        ("gnome-extensions", &["list", "--enabled"]),
        ("gnome-extensions", &["list"]),
        (
            "systemctl",
            &["--user", "show", "cabbie.service", "--property=LoadState"],
        ),
        ("systemctl", &["--user", "is-enabled", "cabbie.service"]),
        (
            "systemctl",
            &["list-units", "--all", "--plain", "--no-legend", "toshy*"],
        ),
        ("systemctl", &["--user", "list-unit-files", "toshy*"]),
    ];
    for (program, args) in allowed {
        assert!(is_read_only(program, args), "{program} {args:?}");
    }
    let refused: &[(&str, &[&str])] = &[
        (
            "gsettings",
            &["set", "org.gnome.mutter", "overlay-key", "''"],
        ),
        ("gsettings", &["reset", "org.gnome.mutter", "overlay-key"]),
        ("gsettings", &["get", "org.gnome.mutter"]),
        ("gnome-extensions", &["enable", "snake@escapefromny"]),
        ("gnome-extensions", &["list", "x"]),
        ("systemctl", &["--user", "enable", "cabbie.service"]),
        ("systemctl", &["--user", "start", "cabbie.service"]),
        ("systemctl", &["stop", "toshy.service"]),
        ("systemctl", &["--user"]),
        ("systemctl", &[]),
        ("sh", &["-c", "true"]),
        ("udevadm", &["trigger"]),
    ];
    for (program, args) in refused {
        assert!(!is_read_only(program, args), "{program} {args:?}");
    }
}

#[test]
fn refused_commands_are_not_run() {
    let err = Real.run("gsettings", &["set", "a", "b", "c"]).unwrap_err();
    assert_eq!(
        err,
        "refused to run `gsettings set a b c`: not a read-only query"
    );
}

#[test]
fn wait_collects_large_output_without_deadlock() {
    let mut child = Command::new("sh")
        .args([
            "-c",
            "head -c 300000 /dev/zero | tr '\\0' x; echo oops >&2; exit 3",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let out = read_pipe(child.stdout.take());
    let err = read_pipe(child.stderr.take());
    assert_eq!(wait(&mut child, Duration::from_secs(20)), Ok(Some(3)));
    assert_eq!(out.join().unwrap().len(), 300_000);
    assert_eq!(err.join().unwrap(), "oops\n");
}

#[test]
fn wait_kills_a_command_that_hangs() {
    let mut child = Command::new("sleep").arg("30").spawn().unwrap();
    let started = Instant::now();
    let result = wait(&mut child, Duration::from_millis(200));
    assert_eq!(result, Err("timed out after 0.2s".into()));
    assert!(started.elapsed() < Duration::from_secs(10));
    // Reaped: the child is gone.
    assert!(child.try_wait().unwrap().is_some());
}

#[test]
fn reads_files_dirs_and_stats() {
    let dir = TempDir::new("fs");
    let file = dir.0.join("a.rules");
    fs::write(&file, b"ok \xff\n").unwrap();
    fs::create_dir(dir.0.join("sub")).unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();

    assert_eq!(Real.read_file(&file).unwrap(), "ok \u{fffd}\n");
    let mut names = Real.list_dir(&dir.0).unwrap();
    names.sort();
    assert_eq!(names, ["a.rules", "sub"]);
    let stat = Real.stat(&file).unwrap();
    assert_eq!(stat.mode, 0o640);
    assert_eq!(stat.uid, fs::metadata(&file).unwrap().uid());
    assert_eq!(
        Real.read_file(&dir.0.join("missing")).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    assert!(Real.list_dir(&dir.0.join("missing")).is_err());
    assert!(Real.stat(&dir.0.join("missing")).is_err());
}

#[test]
fn lists_this_process() {
    let me = std::process::id();
    let procs = Real.processes().unwrap();
    let mine = procs.iter().find(|p| p.pid == me).expect("own pid listed");
    assert!(!mine.comm.is_empty() && !mine.comm.ends_with('\n'));
    assert!(!mine.cmdline.is_empty());
}

#[test]
fn parses_a_proc_entry() {
    let dir = TempDir::new("proc");
    fs::write(dir.0.join("comm"), "python3\n").unwrap();
    fs::write(dir.0.join("cmdline"), b"/usr/bin/python3\0/opt/x.py\0\0").unwrap();
    assert_eq!(
        process(&dir.0, 7),
        Some(Process {
            pid: 7,
            comm: "python3".into(),
            cmdline: vec!["/usr/bin/python3".into(), "/opt/x.py".into()],
        })
    );
    fs::remove_file(dir.0.join("comm")).unwrap();
    assert_eq!(process(&dir.0, 7), None);
}

#[test]
fn env_and_home() {
    assert_eq!(Real.env("CABBIE_DOCTOR_SURELY_UNSET_VAR"), None);
    assert_eq!(
        Real.home(),
        std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .map(PathBuf::from)
    );
}

#[test]
fn load_tree_counts_this_repos_shipped_tree() {
    let defaults = crate::configs_dir::configs_dir("keys").join("keys");
    let loaded = Real.load_tree(&defaults).unwrap();
    assert!(loaded.keymaps > 0, "{loaded:?}");
    assert!(loaded.modmaps > 0, "{loaded:?}");
}

#[test]
fn load_tree_reports_the_first_error_and_the_count() {
    let tmp = TempDir::new("load-tree");
    fs::write(
        tmp.0.join("settings.toml"),
        "[settings]\noption_chars = \"uk\"\n",
    )
    .unwrap();
    let err = Real.load_tree(&tmp.0).unwrap_err();
    assert!(err.starts_with("1 error: "), "{err}");
    assert!(err.contains("settings.toml:2:16"), "{err}");

    fs::write(
        tmp.0.join("settings.toml"),
        "[settings]\noption_chars = \"uk\"\npc_layout = \"nope\"\n",
    )
    .unwrap();
    let err = Real.load_tree(&tmp.0).unwrap_err();
    assert!(err.starts_with("2 errors, first "), "{err}");
}

#[test]
fn load_tree_of_a_missing_root_is_empty() {
    let loaded = Real
        .load_tree(Path::new("/nonexistent/cabbie-doctor-load-tree"))
        .unwrap();
    assert_eq!(
        loaded,
        Loaded {
            keymaps: 0,
            modmaps: 0
        }
    );
}
