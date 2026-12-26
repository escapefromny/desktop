//! `cabbie serve`: set up logging and signals, start the session (D-Bus,
//! runtime toggles, reload, notifications, the KVM watcher: see
//! [`crate::session`]) and run the daemon (`cabbie_devices::serve`) until
//! SIGTERM or SIGINT.
//!
//! Threads: the main thread runs the daemon loop; one thread waits for
//! signals (signal-hook's iterator, no unsafe code here) and turns the
//! first SIGTERM or SIGINT into a shutdown; the daemon starts one thread per
//! open device and the hotplug watcher; the session's threads send on the
//! same channel. A panic on the main thread unwinds through the daemon,
//! whose outputs release every key they pressed.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use cabbie_dbus::reload::DEFAULT_DEBOUNCE;
use cabbie_dbus::runtime::runtime_path;
use cabbie_devices::daemon::{Control, Event};
use cabbie_devices::serve::{Serve, ServeError, ServeEvent, serve};
use cabbie_kvm::WatcherConfig;
use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

use crate::environment::{Readers, describe, detect};
use crate::session::{Bus, Env, Session, warn_log};

/// Runs the daemon: the real one in `main`, a fake in tests.
pub type ServeFn<'a> =
    &'a dyn Fn(Serve, Sender<ServeEvent>, Receiver<ServeEvent>) -> Result<String, ServeError>;

/// The signal's name, for the log.
pub fn signal_name(signal: i32) -> String {
    match signal {
        SIGTERM => "SIGTERM".into(),
        SIGINT => "SIGINT".into(),
        other => format!("signal {other}"),
    }
}

/// Starts the signal thread: the first SIGTERM or SIGINT shuts down.
fn watch_signals(tx: Sender<ServeEvent>) -> std::io::Result<()> {
    let mut signals = Signals::new([SIGTERM, SIGINT])?;
    std::thread::Builder::new()
        .name("cabbie-signals".into())
        .spawn(move || {
            if let Some(signal) = signals.forever().next() {
                let why = signal_name(signal);
                log::info!("{why}: shutting down");
                let _ = tx.send(Event::Control(Control::Shutdown(why)));
            }
        })?;
    Ok(())
}

/// The session's environment for this process: the session bus,
/// `runtime.toml` under the XDG state directory, the KVM watcher over
/// `/proc` and `home`, and the desktop, distro and desktop version
/// `readers` find. `None` without a home directory.
pub fn process_env(roots: &[PathBuf], home: Option<&Path>, readers: &Readers<'_>) -> Option<Env> {
    let home = home.filter(|h| !h.as_os_str().is_empty())?;
    let state = std::env::var_os("XDG_STATE_HOME");
    Some(Env {
        roots: roots.to_vec(),
        bus: Bus::Session,
        runtime: runtime_path(state.as_deref(), Some(home))?,
        kvm: WatcherConfig::new(home.to_path_buf()),
        debounce: DEFAULT_DEBOUNCE,
        log: warn_log(),
        environment: detect(readers),
    })
}

/// `cabbie serve` with the real daemon and signal handling.
pub fn run(roots: &[PathBuf], err: &mut impl Write) -> u8 {
    crate::logging::init();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let Some(env) = process_env(roots, home.as_deref(), &Readers::real()) else {
        let _ = writeln!(
            err,
            "cabbie serve: HOME is not set, so there is nowhere to keep runtime.toml"
        );
        return crate::EXIT_FAILURE;
    };
    log::info!("environment: {}", describe(&env.environment));
    let (tx, rx) = mpsc::channel();
    if let Err(e) = watch_signals(tx.clone()) {
        let _ = writeln!(err, "cabbie serve: cannot watch for signals: {e}");
        return crate::EXIT_FAILURE;
    }
    run_with(env, err, &serve, tx, rx)
}

/// Starts the session and runs `serve_fn` on the channel. Exits 0 after a
/// clean shutdown, 1 when the session could not start (no bus, an invalid
/// config, another cabbie running) or the daemon could not (a missing
/// permission, say), with the reason on `err`.
pub fn run_with(
    env: Env,
    err: &mut impl Write,
    serve_fn: ServeFn<'_>,
    tx: Sender<ServeEvent>,
    rx: Receiver<ServeEvent>,
) -> u8 {
    let (session, opts) = match Session::start(env, &tx) {
        Ok(started) => started,
        Err(e) => {
            let _ = writeln!(err, "cabbie serve: {e}");
            return crate::EXIT_FAILURE;
        }
    };
    let result = serve_fn(opts, tx, rx);
    session.stop();
    match result {
        Ok(why) => {
            log::info!("stopped: {why}");
            0
        }
        Err(e) => {
            let _ = writeln!(err, "cabbie serve: {e}");
            crate::EXIT_FAILURE
        }
    }
}

// `run_with` is tested with the session, over a private bus
// (`session::tests::startup`).
#[cfg(test)]
mod tests {
    use super::*;

    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    const TEST: &str = "serve::tests::the_first_sigterm_or_sigint_shuts_down";
    const LOGGED: &str = "serve::tests::sigterm_is_logged_and_shuts_down_while_a_command_runs";
    /// Set in the child process the signal tests run in.
    const CHILD: &str = "CABBIE_SERVE_SIGNAL_TEST_CHILD";

    /// signal-hook keeps its handlers for the life of the process, so the
    /// test binary would ignore SIGTERM and SIGINT afterwards (a stopped
    /// test run would not stop). The signals are raised in a child: this
    /// binary again, running only `test`. Returns its stdout and stderr,
    /// once it passed.
    fn in_child(test: &str) -> (String, String) {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([test, "--exact", "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            // The log at its default level, info.
            .env_remove("RUST_LOG")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        while child.try_wait().unwrap().is_none() {
            if Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("the signal test did not finish in 30 s");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let out = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        let report = format!("{stdout}{stderr}");
        assert!(out.status.success(), "{report}");
        assert!(stdout.contains(&format!("{test} ... ok")), "{report}");
        assert!(stdout.contains("1 passed"), "{report}");
        assert!(
            !caught(SIGTERM) && !caught(SIGINT),
            "dispositions untouched"
        );
        (stdout, stderr)
    }

    #[test]
    fn the_first_sigterm_or_sigint_shuts_down() {
        if std::env::var_os(CHILD).is_some() {
            return each_signal_shuts_down_once();
        }
        in_child(TEST);
    }

    /// As `cabbie serve` runs: the log on, and the command holding the
    /// streams `main` gives it for its whole run. The signal thread logs
    /// the signal to stderr before it asks for the shutdown; in 0.1.0
    /// `main` held stderr locked, so that line, and the shutdown with it,
    /// never came (B2 in the cabbie-0.1.1 plan).
    #[test]
    fn sigterm_is_logged_and_shuts_down_while_a_command_runs() {
        if std::env::var_os(CHILD).is_some() {
            return sigterm_with_the_log_on();
        }
        let (_, stderr) = in_child(LOGGED);
        assert!(
            stderr.contains("INFO cabbie::serve: SIGTERM: shutting down\n"),
            "{stderr}"
        );
    }

    /// Only ever in the child, like `each_signal_shuts_down_once`.
    fn sigterm_with_the_log_on() {
        assert!(std::env::var_os(CHILD).is_some());
        let (_out, mut err) = crate::streams();
        let _ = writeln!(err, "the command has its streams");
        crate::logging::init();
        let (tx, rx) = mpsc::channel();
        watch_signals(tx).unwrap();
        signal_hook::low_level::raise(SIGTERM).unwrap();
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(Event::Control(Control::Shutdown(why))) => assert_eq!(why, "SIGTERM"),
            other => panic!("no shutdown within 2 s: {other:?}"),
        }
        let _ = writeln!(err, "the command is done");
    }

    /// Both signals in one process: every watcher hears every signal the
    /// process gets, so two raising them at once would race.
    ///
    /// Only ever in the child: run in the test binary itself, it would
    /// leave the binary ignoring SIGTERM and SIGINT and pass anyway.
    fn each_signal_shuts_down_once() {
        assert!(
            std::env::var_os(CHILD).is_some(),
            "the signals are raised only in the child process"
        );
        assert!(
            !caught(SIGTERM) && !caught(SIGINT),
            "the child starts with no handlers"
        );
        for (signal, name) in [(SIGTERM, "SIGTERM"), (SIGINT, "SIGINT")] {
            let (tx, rx) = mpsc::channel();
            watch_signals(tx).unwrap();
            signal_hook::low_level::raise(signal).unwrap();
            match rx.recv().unwrap() {
                Event::Control(Control::Shutdown(why)) => assert_eq!(why, name),
                other => panic!("{other:?}"),
            }
            // The watcher sends once, then stops: its sender is gone.
            assert!(rx.recv().is_err(), "{name}: only one shutdown");
        }
    }

    /// Whether this process has a handler for `signal` (`SigCgt` in
    /// `/proc/self/status`).
    fn caught(signal: i32) -> bool {
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let mask = status
            .lines()
            .find_map(|l| l.strip_prefix("SigCgt:"))
            .unwrap();
        let mask = u64::from_str_radix(mask.trim(), 16).unwrap();
        mask & (1 << (signal - 1)) != 0
    }

    #[test]
    fn signal_names() {
        assert_eq!(signal_name(SIGTERM), "SIGTERM");
        assert_eq!(signal_name(SIGINT), "SIGINT");
        assert_eq!(signal_name(1), "signal 1");
    }
}
