//! `snake dump` as a process: it harvests fixture apps from the directories
//! in its environment and never connects to a bus. The session bus address
//! is a listening socket nobody serves (`BusTrap`): a connection would be
//! seen there, and a client waiting for the bus's answer is stopped by the
//! run's deadline.

mod harvest_support;

use std::io::{ErrorKind, Read};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Runs snake; a run that outlives `DEADLINE` (snake waiting on a bus that
/// never answers) is killed and fails the test.
fn snake(root: &Path, args: &[&str]) -> Output {
    const DEADLINE: Duration = Duration::from_secs(60);
    let mut child = Command::new(env!("CARGO_BIN_EXE_snake"))
        .args(args)
        .env_clear()
        .env("HOME", root.join("home"))
        .env("XDG_DATA_HOME", root.join("home/.local/share"))
        .env("XDG_DATA_DIRS", root.join("share"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("PATH", root.join("bin"))
        .env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", root.join("no-bus").display()))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let drain = |mut pipe: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            pipe.read_to_end(&mut v).unwrap();
            v
        })
    };
    let (out, err) = (drain(Box::new(child.stdout.take().unwrap())), drain(Box::new(child.stderr.take().unwrap())));
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > DEADLINE {
            let _ = child.kill();
            let _ = child.wait();
            panic!("snake {args:?} ran past {DEADLINE:?} (waiting on the bus?)");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    Output { status, stdout: out.join().unwrap(), stderr: err.join().unwrap() }
}

/// A listener at the session bus address `snake` gives, never accepting:
/// any connection to the bus waits in its backlog (RB2-5; a connect to a
/// missing socket left no trace).
struct BusTrap(UnixListener);

impl BusTrap {
    fn at(root: &Path) -> Self {
        let listener = UnixListener::bind(root.join("no-bus")).unwrap();
        listener.set_nonblocking(true).unwrap();
        BusTrap(listener)
    }

    /// Fails when anything connected to the bus.
    fn assert_untouched(&self) {
        match self.0.accept() {
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            other => panic!("something connected to the session bus: {other:?}"),
        }
    }
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn dump_prints_the_tree_and_caches_without_a_bus() {
    let dir = tempfile::tempdir().unwrap();
    harvest_support::write_app(dir.path());
    let bus = BusTrap::at(dir.path());
    let out = snake(dir.path(), &["dump", "com.example.App"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let stdout = text(&out.stdout);
    assert!(stdout.starts_with("App: com.example.App (Example)"), "{stdout}");
    assert!(stdout.contains("menu \"primary_menu\""));
    assert!(stdout.contains("item \"_Open…\" -> win.open  [<Primary>o by title]"));
    assert!(!stdout.contains("[from cache]"));
    let cached: Vec<_> = std::fs::read_dir(dir.path().join("cache/escapefromny/harvest")).unwrap().collect();
    assert_eq!(cached.len(), 1, "one cache file under $XDG_CACHE_HOME/escapefromny");
    let again = snake(dir.path(), &["dump", "com.example.App"]);
    assert!(text(&again.stdout).contains("[from cache]"));
    bus.assert_untouched();
}

#[test]
fn dump_json_by_desktop_path() {
    let dir = tempfile::tempdir().unwrap();
    let desktop = harvest_support::write_app(dir.path());
    let out = snake(dir.path(), &["dump", desktop.to_str().unwrap(), "--json", "--no-cache"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["app_id"], "com.example.App");
    assert_eq!(v["menus"].as_array().unwrap().len(), 3);
    assert!(!dir.path().join("cache").exists(), "--no-cache writes nothing");
}

#[test]
fn dump_reports_failures_with_exit_codes() {
    let dir = tempfile::tempdir().unwrap();
    harvest_support::write_desktop(dir.path(), "com.example.Flat", "[Desktop Entry]\nExec=flatpak run com.example.Flat\n");
    let flat = snake(dir.path(), &["dump", "com.example.Flat"]);
    assert_eq!(flat.status.code(), Some(1));
    assert!(text(&flat.stderr).contains("unsupported: flatpak"), "{}", text(&flat.stderr));
    harvest_support::write_exe(&dir.path().join("bin/wrapped"), b"#!/bin/sh\nexec real \"$@\"\n");
    harvest_support::write_desktop(dir.path(), "com.example.Wrapped", "[Desktop Entry]\nExec=wrapped %U\n");
    let wrapped = snake(dir.path(), &["dump", "com.example.Wrapped"]);
    assert_eq!(wrapped.status.code(), Some(1));
    assert!(text(&wrapped.stderr).contains("unsupported: wrapper"), "{}", text(&wrapped.stderr));
    let missing = snake(dir.path(), &["dump", "com.example.Missing"]);
    assert_eq!(missing.status.code(), Some(1));
    let usage = snake(dir.path(), &["dump"]);
    assert_eq!(usage.status.code(), Some(2));
    assert!(text(&usage.stderr).contains("usage: snake dump"));
}

/// H1-7, the review's two desktop files: Exec is a shell wrapper or a
/// bare `env`, and TryExec names the app.
#[test]
fn dump_falls_back_to_try_exec_when_exec_is_unusable() {
    let dir = tempfile::tempdir().unwrap();
    harvest_support::write_app(dir.path());
    harvest_support::write_desktop(
        dir.path(),
        "com.example.Shell",
        "[Desktop Entry]\nName=Shell\nExec=sh -c \"exampleapp %U\"\nTryExec=exampleapp\n",
    );
    harvest_support::write_desktop(dir.path(), "com.example.Env", "[Desktop Entry]\nName=Env\nExec=env\nTryExec=exampleapp\n");
    for id in ["com.example.Shell", "com.example.Env"] {
        let out = snake(dir.path(), &["dump", id, "--no-cache"]);
        assert!(out.status.success(), "{id}: {}", text(&out.stderr));
        let stdout = text(&out.stdout);
        assert!(stdout.contains("bin/exampleapp"), "{stdout}");
        assert!(stdout.contains("menu \"primary_menu\""), "{stdout}");
    }
}

/// H1-10: `env -i` (no PATH at all) still finds a program in /usr/bin.
/// `true` is an ELF binary with no resources: an empty draft, exit 0.
#[test]
fn dump_without_path_uses_the_default_path() {
    let dir = tempfile::tempdir().unwrap();
    harvest_support::write_desktop(dir.path(), "com.example.True", "[Desktop Entry]\nName=True\nExec=true\n");
    let out = Command::new(env!("CARGO_BIN_EXE_snake"))
        .args(["dump", "com.example.True", "--no-cache"])
        .env_clear()
        .env("HOME", dir.path().join("home"))
        .env("XDG_DATA_DIRS", dir.path().join("share"))
        .env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", dir.path().join("no-bus").display()))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out.stderr));
    let stdout = text(&out.stdout);
    let real = std::fs::canonicalize("/usr/bin/true").or_else(|_| std::fs::canonicalize("/bin/true")).unwrap();
    assert!(stdout.contains(&format!("Binary: {} (", real.display())), "{stdout}");
    assert!(stdout.contains("Menus: 0"), "{stdout}");
}

/// H1-14: `snake dump org.foo.desktop` is an id, even when the current
/// directory holds a file of that name; `./org.foo.desktop` is a path.
#[test]
fn a_bare_desktop_name_is_an_id_not_a_file_in_the_cwd() {
    let dir = tempfile::tempdir().unwrap();
    harvest_support::write_app(dir.path());
    let cwd = dir.path().join("cwd");
    std::fs::create_dir_all(&cwd).unwrap();
    std::fs::write(cwd.join("com.example.Cwd.desktop"), "[Desktop Entry]\nName=Cwd\nExec=exampleapp\n").unwrap();
    let run = |query: &str| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_snake"));
        cmd.args(["dump", query, "--no-cache"]).current_dir(&cwd).env_clear();
        cmd.env("HOME", dir.path().join("home")).env("XDG_DATA_DIRS", dir.path().join("share")).env("PATH", dir.path().join("bin"));
        cmd.env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", dir.path().join("no-bus").display()));
        cmd.output().unwrap()
    };
    let bare = run("com.example.Cwd.desktop");
    assert_eq!(bare.status.code(), Some(1));
    assert!(text(&bare.stderr).contains("no desktop file found for \"com.example.Cwd.desktop\""), "{}", text(&bare.stderr));
    let dotted = run("./com.example.Cwd.desktop");
    assert!(dotted.status.success(), "{}", text(&dotted.stderr));
    assert!(text(&dotted.stdout).starts_with("App: com.example.Cwd (Cwd)"));
    // An id with the suffix still finds the installed file.
    assert!(run("com.example.App.desktop").status.success());
}

/// F4 (gtk4-inject-r2): `snake dump --placements` as a process: it lists
/// the apps the cache names, harvests them again in memory, writes
/// nothing (not even the cache) and never connects to a bus.
#[test]
fn dump_placements_reads_only() {
    let dir = tempfile::tempdir().unwrap();
    harvest_support::write_app(dir.path());
    // Fill the cache the usual way, then keep its bytes.
    assert!(snake(dir.path(), &["dump", "com.example.App"]).status.success());
    let cache = dir.path().join("cache/escapefromny/harvest");
    let files = |d: &Path| {
        let mut v: Vec<_> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().path()).map(|p| (p.clone(), std::fs::read(&p).unwrap())).collect();
        v.sort();
        v
    };
    let before = files(&cache);
    let bus = BusTrap::at(dir.path());
    let out = snake(dir.path(), &["dump", "--placements", "--installed"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let stdout = text(&out.stdout);
    assert!(stdout.starts_with("# snake dump --placements: "), "{stdout}");
    assert!(stdout.contains("# apps: 1 (1 from the harvest cache, 0 more installed)"), "{stdout}");
    assert!(stdout.contains("com.example.App \"Example\" [cache] "), "{stdout}");
    assert_eq!(files(&cache), before, "the report changed the cache");
    bus.assert_untouched();
    // With no cache at all: nothing listed, nothing created.
    let empty = tempfile::tempdir().unwrap();
    let empty_bus = BusTrap::at(empty.path());
    let out = snake(empty.path(), &["dump", "--placements"]);
    assert!(out.status.success());
    assert!(text(&out.stdout).contains("# apps: 0 (0 from the harvest cache)"));
    assert!(!empty.path().join("cache").exists());
    empty_bus.assert_untouched();
    // Options of the other views are refused.
    for args in [&["dump", "--placements", "--frame"][..], &["dump", "--placements", "com.example.App"], &["dump", "--frame", "--placements"]] {
        let out = snake(dir.path(), args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(text(&out.stderr).contains("usage: snake dump --placements [--installed]"), "{args:?}: {}", text(&out.stderr));
    }
}
