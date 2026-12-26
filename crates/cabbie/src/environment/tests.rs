use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;

use super::*;

/// A fake machine: variables, files and command outputs, and a record of
/// every command run.
#[derive(Default)]
struct Machine {
    vars: BTreeMap<&'static str, &'static str>,
    files: BTreeMap<PathBuf, &'static str>,
    commands: BTreeMap<&'static str, Option<&'static str>>,
    ran: RefCell<Vec<String>>,
}

impl Machine {
    fn var(mut self, name: &'static str, value: &'static str) -> Self {
        self.vars.insert(name, value);
        self
    }

    fn file(mut self, path: &str, text: &'static str) -> Self {
        self.files.insert(path.into(), text);
        self
    }

    /// `line` (`program arg...`) prints `out`, or fails when `None`.
    fn cmd(mut self, line: &'static str, out: Option<&'static str>) -> Self {
        self.commands.insert(line, out);
        self
    }

    fn detect(&self) -> Environment {
        let var = |name: &str| self.vars.get(name).map(|v| (*v).to_owned());
        let file = |path: &Path| self.files.get(path).map(|t| (*t).to_owned());
        let run = |program: &str, args: &[&str]| {
            let line = std::iter::once(program)
                .chain(args.iter().copied())
                .collect::<Vec<_>>()
                .join(" ");
            self.ran.borrow_mut().push(line.clone());
            self.commands
                .get(line.as_str())
                .copied()
                .flatten()
                .map(str::to_owned)
        };
        detect(&Readers {
            var: &var,
            file: &file,
            run: &run,
        })
    }

    fn ran(&self) -> Vec<String> {
        self.ran.borrow().clone()
    }
}

fn env(desktop: &str, distro: &str, version: Option<u32>) -> Environment {
    Environment {
        desktop: desktop.into(),
        distro: distro.into(),
        desktop_version: version,
    }
}

const SHELL: &str = "gnome-shell --version";

#[test]
fn ubuntu_gnome_is_gnome_on_ubuntu_with_the_shells_version() {
    let m = Machine::default()
        .var("XDG_CURRENT_DESKTOP", "ubuntu:GNOME")
        .file(
            OS_RELEASE,
            "NAME=\"Ubuntu\"\nID=ubuntu\nVERSION_ID=\"26.04\"\n",
        )
        .cmd(SHELL, Some("GNOME Shell 49.1\n"));
    assert_eq!(m.detect(), env("gnome", "ubuntu", Some(49)));
    assert_eq!(m.ran(), [SHELL], "run once");
}

#[test]
fn the_desktop_falls_back_through_the_session_variables() {
    let m = Machine::default()
        .var("XDG_CURRENT_DESKTOP", "")
        .var("XDG_SESSION_DESKTOP", "sway");
    assert_eq!(m.detect().desktop, "sway");
    let m = Machine::default().var("DESKTOP_SESSION", "plasma");
    assert_eq!(m.detect().desktop, "kde");
}

#[test]
fn kde_reads_its_session_version_and_runs_nothing() {
    let m = Machine::default()
        .var("XDG_CURRENT_DESKTOP", "KDE")
        .var("KDE_SESSION_VERSION", "6")
        .cmd(SHELL, Some("GNOME Shell 49.1\n"));
    assert_eq!(m.detect(), env("kde", "", Some(6)));
    assert!(m.ran().is_empty());
}

#[test]
fn other_desktops_have_no_version_and_run_nothing() {
    let m = Machine::default()
        .var("XDG_CURRENT_DESKTOP", "sway")
        .var("KDE_SESSION_VERSION", "6")
        .cmd(SHELL, Some("GNOME Shell 49.1\n"));
    assert_eq!(m.detect(), env("sway", "", None));
    assert!(m.ran().is_empty());
}

#[test]
fn nothing_to_read_is_all_blank_and_runs_nothing() {
    let m = Machine::default().cmd(SHELL, Some("GNOME Shell 49.1\n"));
    assert_eq!(m.detect(), Environment::default());
    assert!(m.ran().is_empty(), "no desktop, so no gnome-shell");
}

#[test]
fn a_failed_or_odd_gnome_shell_leaves_the_version_unknown() {
    for out in [None, Some(""), Some("gnome-shell: not a version\n")] {
        let m = Machine::default()
            .var("XDG_CURRENT_DESKTOP", "GNOME")
            .cmd(SHELL, out);
        assert_eq!(m.detect(), env("gnome", "", None), "{out:?}");
        assert_eq!(m.ran(), [SHELL]);
    }
}

#[test]
fn the_distro_falls_back_to_lsb_release() {
    let m = Machine::default().file(LSB_RELEASE, "DISTRIB_ID=Ubuntu\n");
    assert_eq!(m.detect().distro, "ubuntu");
    let m = Machine::default()
        .file(OS_RELEASE, "ID=linuxmint\n")
        .file(LSB_RELEASE, "DISTRIB_ID=Ubuntu\n");
    assert_eq!(m.detect().distro, "mint", "os-release first");
    let m = Machine::default().file(OS_RELEASE, "VERSION_ID=1\n");
    assert_eq!(m.detect().distro, "", "neither names one");
}

#[test]
fn describe_shows_blanks_as_unknown() {
    assert_eq!(
        describe(&env("gnome", "ubuntu", Some(49))),
        "desktop gnome, distro ubuntu, desktop_version 49"
    );
    assert_eq!(
        describe(&Environment::default()),
        "desktop unknown, distro unknown, desktop_version unknown"
    );
}

#[test]
fn the_real_readers_read_this_process() {
    let real = Readers::real();
    assert!((real.var)("PATH").is_some());
    assert_eq!((real.var)("CABBIE_TEST_SURELY_UNSET_VARIABLE"), None);
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    assert!(
        (real.file)(&manifest)
            .unwrap()
            .contains("name = \"cabbie\"")
    );
    assert_eq!((real.file)(Path::new("/nonexistent/cabbie")), None);
    assert_eq!(
        (real.run)("sh", &["-c", "echo ok"]).as_deref(),
        Some("ok\n")
    );
}

const SHORT: Duration = Duration::from_millis(300);

#[test]
fn command_stdout_is_the_output_of_a_command_that_succeeded() {
    let out = command_stdout("sh", &["-c", "echo GNOME Shell 49.1"], COMMAND_TIMEOUT);
    assert_eq!(out.as_deref(), Some("GNOME Shell 49.1\n"));
}

#[test]
fn command_stdout_is_none_for_a_failed_missing_or_garbled_command() {
    let fail = command_stdout("sh", &["-c", "echo 49; exit 3"], COMMAND_TIMEOUT);
    assert_eq!(fail, None);
    let missing = command_stdout("/nonexistent/cabbie-no-such-program", &[], COMMAND_TIMEOUT);
    assert_eq!(missing, None);
    let garbled = command_stdout("sh", &["-c", "printf '\\377'"], COMMAND_TIMEOUT);
    assert_eq!(garbled, None);
}

#[test]
fn a_hung_command_is_killed_at_the_deadline() {
    let start = Instant::now();
    assert_eq!(command_stdout("sleep", &["30"], SHORT), None);
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn output_held_open_by_a_straggler_is_given_up_on() {
    // The shell exits at once; the sleep it leaves holds stdout open.
    let start = Instant::now();
    let out = command_stdout("sh", &["-c", "sleep 3 & echo hi"], SHORT);
    assert_eq!(out, None);
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
}
