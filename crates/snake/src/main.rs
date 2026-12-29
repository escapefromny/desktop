mod accels;
mod actions;
mod app_call;
// A1 and G1's API is wider than the daemon uses: cache control (`forget`),
// per-client timeouts, snapshot details and re-exports for the integration
// tests that include `src/atspi` by path. Those files belong to the
// -atspi branch; trimming the API is its call, so only this allow stays.
#[allow(dead_code, unused_imports)]
mod atspi;
#[cfg(test)]
#[path = "atspi/tests/mod.rs"]
mod atspi_tests;
mod bus_names;
mod chords;
mod config;
mod daemon;
mod dbusmenu;
mod defaults;
mod frame;
mod gmenu;
// The headless harness, for `snake probe-accels` only; the tests that
// include it by path use more of its API than the probe does.
#[allow(dead_code)]
mod harness;
mod harvest;
mod layout;
mod menu;
mod model;
mod offered;
mod paths;
mod probe;
mod registrar;
mod resolve;
mod state;
mod watch;
mod window_menus;

use std::collections::HashMap;
use std::io::Write as _;
use std::sync::Arc;
use tokio::sync::Mutex;
use zbus::{connection, Connection, Result};

use daemon::Daemon;
use registrar::Registrar;
use state::{FrameContext, State};

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------

fn main() -> Result<()> {
    // Subcommands that only read files run before (and without) any bus
    // connection or async runtime.
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The product version, which the installer checks against the tree it
    // built from; it must never start the daemon.
    if matches!(args.first().map(String::as_str), Some("--version" | "-V")) {
        println!("snake {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("dump") {
        let env = harvest::HarvestEnv::from_env();
        let rest: Vec<String> = args[1..].iter().filter(|a| *a != resolve::dump::FLAG).cloned().collect();
        let (out, err) = (&mut std::io::stdout(), &mut std::io::stderr());
        let placements: Vec<String> = rest.iter().filter(|a| *a != resolve::placements::FLAG).cloned().collect();
        let code = if placements.len() < rest.len() {
            if rest.len() < args.len() - 1 {
                let _ = writeln!(err, "snake dump: {} takes no --frame\n{}", resolve::placements::FLAG, resolve::placements::USAGE);
                2
            } else {
                resolve::placements::run(&placements, env, out, err)
            }
        } else if rest.len() < args.len() - 1 {
            resolve::dump::run(&rest, env, out, err)
        } else {
            harvest::dump::run(&rest, env, out, err)
        };
        std::process::exit(code);
    }
    // Only on explicit command: nothing else starts the probe.
    if args.first().map(String::as_str) == Some("probe-accels") {
        let (out, err) = (&mut std::io::stdout(), &mut std::io::stderr());
        std::process::exit(probe::run(&args[1..], harvest::HarvestEnv::from_env(), out, err));
    }
    run_daemon()
}

#[tokio::main]
async fn run_daemon() -> Result<()> {
    let conn = Connection::session().await?;
    let signal_conn = Arc::new(Mutex::new(None));
    let focus_seq = Arc::default();

    let state = State {
        registrations: Arc::new(Mutex::new(HashMap::new())),
        pid_registrations: Arc::new(Mutex::new(HashMap::new())),
        window_menus: Arc::default(),
        conn: conn.clone(),
        daemon_conn: signal_conn.clone(),
        frame: Arc::new(Mutex::new(FrameContext::default())),
        focus_seq: Arc::clone(&focus_seq),
        focus_started: Arc::default(),
        offered: Arc::default(),
        late: Arc::default(),
        late_reads: Arc::default(),
        layout_watch_cancel: Arc::new(Mutex::new(None)),
        layout_watch_key: Arc::new(Mutex::new(String::new())),
        tokio_handle: tokio::runtime::Handle::current(),
        a11y: Arc::new(daemon::a11y::A11y::new(conn.clone(), tokio::runtime::Handle::current())),
        harvests: Arc::new(daemon::harvests::Harvests::new(harvest::HarvestEnv::from_env())),
        chords: chords::Chords::new(conn.clone(), signal_conn, focus_seq, tokio::runtime::Handle::current()),
        display_names: Arc::new(daemon::names::DisplayNames::read(&config::curated::MenuDirs::from_env())),
    };

    // The names are claimed after the objects are served, by bus_names,
    // which neither replaces an owner nor lets snake be replaced.
    let daemon_conn = connection::Builder::session()?
        .serve_at(
            "/com/canonical/AppMenu/Registrar",
            Registrar {
                state: state.clone(),
            },
        )?
        .serve_at(
            "/com/escapefromny/snake",
            Daemon {
                state: state.clone(),
            },
        )?
        .serve_at("/com/escapefromny/snake", window_menus::Windows { state: state.clone() })?
        .build()
        .await?;

    if let Err(err) = bus_names::claim(&daemon_conn).await {
        eprintln!("[escapefromny] {err}");
        let code = match err {
            bus_names::ClaimError::Taken(_) => bus_names::EXIT_NAME_TAKEN,
            bus_names::ClaimError::Bus(..) => 1,
        };
        std::process::exit(code);
    }

    // Store the daemon connection so layout watchers can emit signals on it
    *state.daemon_conn.lock().await = Some(daemon_conn);
    state.chords.watch();

    println!("[escapefromny] Listening on session bus");
    println!("[escapefromny]   - com.canonical.AppMenu.Registrar (dbusmenu apps)");
    println!("[escapefromny]   - com.escapefromny.snake (on-demand menu server)");

    // Keep the daemon alive
    std::future::pending::<()>().await;

    Ok(())
}
