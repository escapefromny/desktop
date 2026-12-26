//! End-to-end checks of the built `cabbie` binary's exit statuses and output.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn cabbie(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cabbie"))
        .args(args)
        .output()
        .expect("failed to run the cabbie binary")
}

// `cabbie serve` is never run here: it would start the real daemon and grab
// the machine's keyboards. The device tests run its serve path in test mode.
/// `cabbie context` asks a bus that does not exist here, never the user's.
#[test]
fn context_without_a_bus_exits_one() {
    let output = Command::new(env!("CARGO_BIN_EXE_cabbie"))
        .arg("context")
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/nonexistent/cabbie-test-bus",
        )
        .output()
        .expect("failed to run the cabbie binary");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(
        err.starts_with("cabbie context: cannot connect to the session bus: "),
        "{err}"
    );
}

/// `cabbie devices` reads sysfs only, so it is safe to run on any machine.
#[test]
fn devices_lists_without_opening_anything() {
    let output = Command::new(env!("CARGO_BIN_EXE_cabbie"))
        .arg("devices")
        .env("HOME", "/nonexistent/cabbie-test-home")
        .output()
        .expect("failed to run the cabbie binary");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !Path::new("/dev/input").is_dir() {
        assert_eq!(output.status.code(), Some(1), "{stderr}");
        assert!(
            stderr.starts_with("cabbie devices: cannot list "),
            "{stderr}"
        );
        return;
    }
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(!stdout.is_empty());
    // Every block starts with its node and names a class and a reason.
    let blocks: Vec<&str> = stdout
        .split("\n\n")
        .filter(|b| !b.trim().is_empty())
        .collect();
    for block in &blocks {
        if *block == "no input devices\n" {
            continue;
        }
        assert!(block.starts_with("/dev/input/event"), "{block}");
        assert!(block.contains("\n  class: "), "{block}");
        assert!(block.contains("\n  id: b"), "{block}");
        assert!(block.contains("\n  reason: "), "{block}");
    }
}

#[test]
fn usage_error_exits_two() {
    let output = cabbie(&["test", "Cmd-W"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("cabbie: `test` needs `--app <class>`\n"),
        "{stderr}"
    );
    assert!(stderr.contains("Usage: cabbie <command>"), "{stderr}");

    assert_eq!(cabbie(&[]).status.code(), Some(2));
}

#[test]
fn help_and_version_exit_zero() {
    let help = cabbie(&["--help"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&help.stdout).starts_with("Usage: cabbie"));

    let version = cabbie(&["--version"]);
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&version.stdout), "cabbie 0.2.0\n");
}

/// A fresh temporary directory, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("cabbie-cli-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn write(&self, rel: &str, contents: &str) -> PathBuf {
        let path = self.0.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, contents).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn check_in(cwd: &Path, home: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_cabbie"))
        .arg("check")
        .args(args)
        .current_dir(cwd)
        .env("HOME", home)
        .output()
        .expect("failed to run the cabbie binary");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

const BAD_KEYMAP: &str =
    "[[keymap]]\nname = \"k\"\n[keymap.map]\n\"Cmd-Nope\" = \"A\"\nB = { text = \"é\" }\n";

#[test]
fn check_a_tree_directory() {
    let s = Scratch::new("tree");
    s.write("t/keymaps/10-ok.toml", "[[keymap]]\nname = \"ok\"\n");
    assert_eq!(
        check_in(&s.0, &s.0, &["t"]),
        (Some(0), "ok\n".into(), String::new())
    );
    s.write("t/keymaps/20-bad.toml", BAD_KEYMAP);
    let (code, out, err) = check_in(&s.0, &s.0, &["t"]);
    assert_eq!(code, Some(1));
    assert_eq!(out, "");
    assert_eq!(
        err,
        "t/keymaps/20-bad.toml:4:6: unknown key `Nope`\n\
         t/keymaps/20-bad.toml:5:15: `text` types US-layout keys, and 'é' has none; use `unicode`\n"
    );
}

#[test]
fn check_a_relative_file_resolves_its_tree_from_the_working_directory() {
    let s = Scratch::new("relfile");
    s.write("groups.toml", "[app]\nterms = \"kitty\"\n");
    s.write(
        "keymaps/k.toml",
        "[[keymap]]\nname = \"k\"\nwhen = { app = \"@terms\" }\n",
    );
    s.write("keymaps/other.toml", "[[keymap]]\n");
    let (code, out, err) = check_in(&s.0, &s.0, &["keymaps/k.toml"]);
    assert_eq!(
        (code, out.as_str(), err.as_str()),
        (Some(0), "ok\n", ""),
        "other.toml's error is not k.toml's"
    );
}

#[test]
fn check_with_no_path_loads_the_user_tree_from_home() {
    let s = Scratch::new("home");
    s.write(".config/escapefromny/keys/keymaps/20-bad.toml", BAD_KEYMAP);
    let (code, out, err) = check_in(&s.0, &s.0, &[]);
    assert_eq!(code, Some(1));
    assert_eq!(out, "");
    let expected = format!(
        "{}/.config/escapefromny/keys/keymaps/20-bad.toml:4:6: unknown key `Nope`",
        s.0.display()
    );
    assert!(err.lines().any(|l| l == expected), "{err}");
    assert_eq!(err.lines().count(), 2, "{err}");
}

fn test_in(home: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_cabbie"))
        .arg("test")
        .args(args)
        .env("HOME", home)
        .output()
        .expect("failed to run the cabbie binary");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn test_reports_the_user_keymap_that_fires() {
    let s = Scratch::new("test-cmd");
    s.write(
        ".config/escapefromny/keys/keymaps/50-mine.toml",
        "[[keymap]]\nname = \"Mine\"\nwhen = { app = \"firefox\", kbtype = \"ibm\" }\n[keymap.map]\n\"Cmd-W\" = \"Ctrl-F4\"\n",
    );
    let (code, out, err) = test_in(
        &s.0,
        &[
            "--app",
            "firefox",
            "--kbtype",
            "ibm",
            "Cmd-W",
            "keys:LEFTALT+W",
        ],
    );
    assert_eq!((code, err.as_str()), (Some(0), ""));
    assert!(
        out.starts_with("cabbie-test 1\ncontext: gui\nkbtype: ibm\n"),
        "{out}"
    );
    let fired = format!(
        "  keymap: {}/.config/escapefromny/keys/keymaps/50-mine.toml:1:1 \"Mine\": \"Cmd-W\" = \"Ctrl-F4\"\n  output: Ctrl-F4\n",
        s.0.display()
    );
    assert_eq!(out.matches(&fired).count(), 2, "both steps fire it: {out}");
}

#[test]
fn test_with_a_broken_tree_exits_one() {
    let s = Scratch::new("test-broken");
    s.write(".config/escapefromny/keys/keymaps/20-bad.toml", BAD_KEYMAP);
    let (code, out, err) = test_in(&s.0, &["--app", "firefox", "Cmd-W"]);
    assert_eq!(code, Some(1));
    assert_eq!(out, "");
    assert!(err.contains("20-bad.toml:4:6: unknown key `Nope`"), "{err}");
}

#[test]
fn test_with_a_bad_value_exits_two() {
    let s = Scratch::new("test-value");
    let (code, out, err) = test_in(&s.0, &["--app", "firefox", "--taps", "0", "Cmd-W"]);
    assert_eq!(code, Some(2));
    assert_eq!(out, "");
    assert_eq!(
        err,
        "cabbie test: `--taps 0`: expected a number from 1 to 100\n"
    );
}

/// Runs the real, read-only doctor on the build host. Its verdicts depend
/// on the host, so this checks the report's shape and that the exit status
/// agrees with it. stdin is not a terminal here, so it never prompts.
#[test]
fn doctor_reports_every_check_and_exits_by_its_verdict() {
    for args in [&["doctor", "--non-interactive"][..], &["doctor"]] {
        let output = cabbie(args);
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.stderr.is_empty(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let lines: Vec<&str> = stdout.lines().collect();
        let checks: Vec<&&str> = lines
            .iter()
            .filter(|l| {
                ["PASS  ", "WARN  ", "FAIL  "]
                    .iter()
                    .any(|p| l.starts_with(p))
            })
            .collect();
        assert_eq!(checks.len(), 15, "{stdout}");
        let summary = lines.last().expect("a summary line");
        assert!(summary.ends_with(" failed"), "{stdout}");
        let failed = checks.iter().any(|l| l.starts_with("FAIL"));
        assert_eq!(
            output.status.code(),
            Some(if failed { 1 } else { 0 }),
            "{stdout}"
        );
        for (i, line) in lines.iter().enumerate().take(lines.len() - 1) {
            let is_check = checks.contains(&line);
            let is_fix = line.trim_start().starts_with("fix: ");
            assert!(is_check || is_fix, "line {i}: {line}");
        }
    }
}
