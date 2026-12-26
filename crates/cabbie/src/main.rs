//! The `cabbie` binary: Mac-style keyboard remapping for Linux.
//!
//! This crate wires the libraries together behind the subcommands in the
//! spec (`serve`, `devices`, `check`, `test`, `context`, `doctor`). It owns
//! argument parsing, process exit codes and user-facing output; behavior
//! lives in the library crates.

mod check;
mod cli;
mod context;
mod devices;
mod doctor;
mod environment;
mod logging;
mod probe;
mod serve;
mod session;

#[cfg(test)]
#[path = "../../../tools/configs_dir.rs"]
mod configs_dir;

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use cli::{Command, USAGE};

/// Exit status for a subcommand that failed.
const EXIT_FAILURE: u8 = 1;

/// Exit status for a malformed command line.
const EXIT_USAGE: u8 = 2;

fn main() -> ExitCode {
    let home = std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from);
    let roots = cabbie_config::default_roots(home.as_deref());
    let (mut out, mut err) = streams();
    let status = run(std::env::args_os().skip(1), &roots, &mut out, &mut err);
    ExitCode::from(status)
}

/// stdout and stderr, as every command writes them: not locked, so each
/// write takes the lock only for itself. `cabbie serve` runs for the whole
/// session, and its other threads write to stderr as well: the log, and
/// whatever a library prints. A lock held for the whole command blocked
/// every one of them for good in 0.1.0, and with them the shutdown on
/// SIGTERM (B2 in the cabbie-0.1.1 plan).
fn streams() -> (io::Stdout, io::Stderr) {
    (io::stdout(), io::stderr())
}

/// Parses `args` and runs the command, returning the process exit status.
/// `roots` are the config trees to load, lowest priority first.
fn run(
    args: impl IntoIterator<Item = OsString>,
    roots: &[PathBuf],
    out: &mut impl Write,
    err: &mut impl Write,
) -> u8 {
    // Write failures (for example a closed stdout) cannot be reported
    // anywhere useful, so they are ignored and only the status matters.
    match cli::parse(args) {
        Ok(Command::Help) => {
            let _ = writeln!(out, "{USAGE}");
            0
        }
        Ok(Command::Version) => {
            let _ = writeln!(out, "cabbie {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Ok(Command::Check { path }) => check::run(path.as_deref(), roots, out, err),
        Ok(Command::Test(args)) => probe::run(&args, roots, out, err),
        Ok(Command::Doctor { non_interactive }) => {
            doctor::run(&doctor::Real, !non_interactive, roots, out)
        }
        Ok(Command::Serve) => serve::run(roots, err),
        Ok(Command::Devices) => devices::run(
            roots,
            &cabbie_devices::linux::sysfs::Roots::default(),
            out,
            err,
        ),
        Ok(Command::Context) => context::run(&session::Bus::Session, out, err),
        Err(e) => {
            let _ = writeln!(err, "cabbie: {e}\n\n{USAGE}");
            EXIT_USAGE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Roots that do not exist: an empty, valid tree.
    fn no_roots() -> Vec<PathBuf> {
        vec![PathBuf::from("/nonexistent/cabbie-test-root")]
    }

    fn run_args(args: &[&str]) -> (u8, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run(
            args.iter().map(OsString::from),
            &no_roots(),
            &mut out,
            &mut err,
        );
        (
            status,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    // `serve` and `context` are never run here: one would start the real
    // daemon, the other ask the user's session bus. Both are tested in
    // `session` on a private bus.
    #[test]
    fn test_of_an_empty_tree_goes_out_through_the_role_defaults() {
        let (status, out, err) = run_args(&["test", "--app", "firefox", "Cmd-W", "Cmd-Q"]);
        assert_eq!(err, "");
        assert_eq!(status, 0);
        assert_eq!(
            out,
            "cabbie-test 1\ncontext: gui\nkbtype: apple\n\
             step: Cmd-W\n  defaults: Cmd-W\n  output: Ctrl-W\n  events: +LEFTCTRL, +W, -W, -LEFTCTRL\n\
             step: Cmd-Q\n  defaults: Cmd-Q\n  output: Ctrl-Q\n  events: +LEFTCTRL, +Q, -Q, -LEFTCTRL\n"
        );
    }

    #[test]
    fn test_with_a_bad_value_is_a_usage_error() {
        let (status, out, err) = run_args(&["test", "--app", "x", "--kbtype", "mac", "C"]);
        assert_eq!(status, EXIT_USAGE);
        assert_eq!(out, "");
        assert_eq!(
            err,
            "cabbie test: unknown keyboard type `mac`; expected apple, windows, ibm, chromebook or pc\n"
        );
    }

    #[test]
    fn check_of_an_empty_tree_is_ok() {
        assert_eq!(run_args(&["check"]), (0, "ok\n".into(), String::new()));
    }

    #[test]
    fn check_of_a_missing_path_fails_with_the_error() {
        let (status, out, err) = run_args(&["check", "/nonexistent/cabbie-test/keymaps/x.toml"]);
        assert_eq!(status, EXIT_FAILURE);
        assert_eq!(out, "");
        assert_eq!(
            err,
            "/nonexistent/cabbie-test/keymaps/x.toml: no such file or directory\n"
        );
    }

    #[test]
    fn help_prints_usage_and_succeeds() {
        for args in [
            &["--help"][..],
            &["-h"],
            &["serve", "--help"],
            &["test", "-h"],
        ] {
            let (status, out, err) = run_args(args);
            assert_eq!(status, 0, "{args:?}");
            assert_eq!(out, format!("{USAGE}\n"));
            assert_eq!(err, "");
        }
    }

    #[test]
    fn version_prints_package_version() {
        for flag in ["--version", "-V"] {
            let (status, out, err) = run_args(&[flag]);
            assert_eq!(status, 0);
            assert_eq!(out, "cabbie 0.2.0\n");
            assert_eq!(err, "");
        }
    }

    #[test]
    fn usage_errors_exit_two_with_message_and_usage() {
        let (status, out, err) = run_args(&["frobnicate"]);
        assert_eq!(status, EXIT_USAGE);
        assert_eq!(out, "");
        assert_eq!(
            err,
            format!("cabbie: unknown command `frobnicate`\n\n{USAGE}\n")
        );

        let (status, _, err) = run_args(&[]);
        assert_eq!(status, EXIT_USAGE);
        assert!(err.starts_with("cabbie: no command given\n"));
    }

    #[test]
    fn closed_output_does_not_change_status() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let roots = no_roots();
        let help = run([OsString::from("--help")], &roots, &mut Closed, &mut Closed);
        assert_eq!(help, 0);
        let missing = [
            OsString::from("check"),
            OsString::from("/nonexistent/cabbie-test/keymaps/x.toml"),
        ];
        assert_eq!(run(missing, &roots, &mut Closed, &mut Closed), EXIT_FAILURE);
        let check = run([OsString::from("check")], &roots, &mut Closed, &mut Closed);
        assert_eq!(check, 0);
    }
}
