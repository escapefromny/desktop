//! The command line, the exit statuses before anything is started, the
//! no-`shortcuts`-action rule, and where the probe may be reached from.

use std::path::{Path, PathBuf};

use super::super::live::{check_actions, Failure};
use super::super::*;
use crate::harvest::HarvestEnv;

/// Runs the probe with an environment that finds no app at all.
fn probe(args: &[&str]) -> (i32, String, String) {
    let env = HarvestEnv {
        data_dirs: vec![PathBuf::from("/nonexistent/share")],
        path_dirs: vec![PathBuf::from("/nonexistent/bin")],
        lib_dirs: vec![],
        cache_dir: None,
    };
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args, env, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn help_documents_usage_and_every_exit_status() {
    for flag in ["--help", "-h"] {
        let (code, out, _) = probe(&[flag]);
        assert_eq!(code, 0);
        assert_eq!(out, HELP);
    }
    assert!(HELP.starts_with(USAGE));
    for code in [
        EXIT_USAGE,
        EXIT_APP,
        EXIT_HARNESS,
        EXIT_NO_SHORTCUTS,
        EXIT_DIALOG,
        EXIT_WRITE,
        EXIT_TEARDOWN,
    ] {
        assert!(
            HELP.contains(&format!("\n  {code}  ")),
            "exit {code} is not documented"
        );
    }
    assert_eq!(
        TOOL,
        format!("snake probe-accels {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn usage_errors_exit_1() {
    for args in [
        &[][..],
        &["--out"],
        &["org.example.App", "--out"],
        &["org.example.App", "--out", "/tmp", "--out", "/tmp"],
        &["org.example.App", "org.example.Other"],
        &["--frobnicate", "org.example.App"],
        &["nautilus"],
        &["/usr/share/applications/org.example.App.desktop"],
        &["../org.example.App"],
    ] {
        let (code, out, err) = probe(args);
        assert_eq!(code, EXIT_USAGE, "{args:?}: {err}");
        assert!(err.contains(USAGE), "{err}");
        assert!(out.is_empty());
    }
}

#[test]
fn an_output_that_is_not_a_directory_exits_6_before_anything_runs() {
    let (code, _, err) = probe(&["org.example.App", "--out", "/nonexistent/dir"]);
    assert_eq!(code, EXIT_WRITE);
    assert!(err.contains("/nonexistent/dir: not a directory"), "{err}");
}

#[test]
fn an_app_that_is_not_installed_exits_2() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().to_str().unwrap();
    let (code, _, err) = probe(&["org.example.App", "--out", out]);
    assert_eq!(code, EXIT_APP);
    assert!(err.contains("no org.example.App.desktop"), "{err}");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn an_app_without_a_shortcuts_action_is_refused_with_what_it_exports() {
    let actions: Vec<String> = ["quit", "about", "new-window"].map(String::from).to_vec();
    match check_actions(&actions, "/org/example/App") {
        Err(Failure::NoShortcuts(m)) => {
            assert!(
                m.contains("no `shortcuts` action at /org/example/App"),
                "{m}"
            );
            assert!(m.contains("it exports: about, new-window, quit"), "{m}");
        }
        other => panic!("{other:?}"),
    }
    match check_actions(&[], "/org/example/App") {
        Err(Failure::NoShortcuts(m)) => assert!(m.contains("it exports: none"), "{m}"),
        other => panic!("{other:?}"),
    }
    // A name that only contains it is not it.
    let near: Vec<String> = ["show-shortcuts", "shortcuts-window"]
        .map(String::from)
        .to_vec();
    assert!(check_actions(&near, "/x/y").is_err());
    let with: Vec<String> = ["quit", "shortcuts"].map(String::from).to_vec();
    assert_eq!(check_actions(&with, "/x/y"), Ok(()));
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

#[test]
fn only_the_command_line_reaches_the_probe_and_the_harness() {
    let mut files = Vec::new();
    rust_files(&src(), &mut files);
    for f in files {
        let rel = f.strip_prefix(src()).unwrap().to_str().unwrap().to_string();
        if rel == "main.rs" || rel.starts_with("probe/") || rel.starts_with("harness/") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap();
        for needle in ["probe::", "harness::", "crate::probe", "crate::harness"] {
            assert!(!text.contains(needle), "{rel} uses {needle}");
        }
    }
    let main = std::fs::read_to_string(src().join("main.rs")).unwrap();
    assert_eq!(main.matches("probe::run(").count(), 1);
    assert!(!main.contains("harness::"));
}

#[test]
fn the_probe_names_no_app() {
    let mut files = Vec::new();
    rust_files(&src().join("probe"), &mut files);
    rust_files(&src().join("harness"), &mut files);
    for f in files
        .iter()
        .filter(|f| !f.components().any(|c| c.as_os_str() == "tests"))
    {
        let text = std::fs::read_to_string(f).unwrap().to_lowercase();
        for name in [
            "org.gnome.",
            "nautilus",
            "texteditor",
            "text-editor",
            "loupe",
            "papers",
            "control-center",
        ] {
            assert!(!text.contains(name), "{} names {name}", f.display());
        }
    }
}
