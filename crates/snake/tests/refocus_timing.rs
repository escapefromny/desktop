//! Acceptance A2 of B1-12 to B1-14: how long a refocus of an installed
//! app's window takes, on a real snake in the headless harness, from
//! FocusChanged sent to its reply (the first frame), and to the enriched
//! update (MenusChanged received, and the extension's refetch answered).
//! The test plays the extension: on MenusChanged it calls FocusChanged
//! again with the same arguments. Between refocuses another window (an app
//! with no AT-SPI, as Zed) has the focus. Prints the samples and their
//! median and range; asserts only that every reply has menus.
//!
//! Opt-in: `SNAKE_HEADLESS_TESTS=1 cargo test --test refocus_timing --
//! --ignored --nocapture`. The accelerator tables are the configs
//! checkout's (`$EFNY_CONFIGS_DIR/accels`, else `accels/` of `configs`
//! beside the code repository; see `tools/configs_dir.rs`);
//! no curated menu is used.

mod atspi_support;
#[path = "../../../tools/configs_dir.rs"]
mod configs_dir;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use atspi_support::keyboard::ESCAPE;
use atspi_support::settle::{overview_active, tap_until};
use atspi_support::{a11y, enabled, Display, Harness};
use zbus::blocking::{Connection, MessageIterator};
use zbus::MatchRule;

const SNAKE: &str = "com.escapefromny.snake";
const PATH: &str = "/com/escapefromny/snake";
/// Refocuses measured per app, after `WARM` unmeasured ones.
const RUNS: usize = 9;
const WARM: usize = 2;
/// No MenusChanged for this long: the focus is done.
const QUIET: Duration = Duration::from_millis(1500);

type Args = (
    String,
    String,
    u32,
    u32,
    String,
    String,
    String,
    String,
    String,
);

fn call(
    c: &Connection,
    method: &str,
    body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
) -> String {
    let reply = c
        .call_method(Some(SNAKE), PATH, Some(SNAKE), method, body)
        .unwrap();
    reply.body().deserialize::<String>().unwrap()
}

/// When each MenusChanged reached the test.
fn menus_changed(c: &Connection) -> mpsc::Receiver<Instant> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(SNAKE)
        .unwrap()
        .member("MenusChanged")
        .unwrap()
        .build();
    let iter = MessageIterator::for_match_rule(rule, c, None).unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for msg in iter {
            if msg.is_err() || tx.send(Instant::now()).is_err() {
                return;
            }
        }
    });
    rx
}

/// One refocus: the first reply, and per update, MenusChanged and the
/// refetch's reply, all from FocusChanged sent.
struct Sample {
    first: Duration,
    signals: Vec<Duration>,
    refetches: Vec<Duration>,
}

fn has_menus(reply: &str) -> bool {
    let json: serde_json::Value = serde_json::from_str(reply).unwrap();
    json["items"].as_array().is_some_and(|i| !i.is_empty())
}

/// FocusChanged for `args`, then the extension's refetch for each
/// MenusChanged until `QUIET`.
fn refocus(c: &Connection, changed: &mpsc::Receiver<Instant>, args: &Args) -> Sample {
    while changed.try_recv().is_ok() {}
    let t0 = Instant::now();
    let reply = call(c, "FocusChanged", args);
    let first = t0.elapsed();
    assert!(has_menus(&reply), "{reply}");
    let (mut signals, mut refetches) = (vec![], vec![]);
    while let Ok(at) = changed.recv_timeout(QUIET) {
        signals.push(at - t0);
        assert!(has_menus(&call(c, "FocusChanged", args)));
        refetches.push(t0.elapsed());
    }
    Sample {
        first,
        signals,
        refetches,
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn row(label: &str, mut v: Vec<Duration>) {
    if v.is_empty() {
        eprintln!("  {label:<34} none");
        return;
    }
    v.sort();
    let list: Vec<String> = v.iter().map(|d| format!("{:.1}", ms(*d))).collect();
    eprintln!(
        "  {label:<34} n={} median {:.1} ms, range {:.1}..{:.1} ms  [{}]",
        v.len(),
        ms(v[v.len() / 2]),
        ms(v[0]),
        ms(*v.last().unwrap()),
        list.join(" ")
    );
}

fn configs_accels() -> String {
    configs_dir::configs_dir("accels")
        .join("accels")
        .display()
        .to_string()
}

/// Runs `binary` (`app_id`) in the harness with snake, and measures.
fn measure(binary: &str, app_id: &str, object_path: &str) {
    if !std::path::Path::new(binary).exists() {
        eprintln!("skipped: {binary} is not installed");
        return;
    }
    let Some(mut h) = Harness::start(Display::Shell) else {
        return;
    };
    let kb = h.keyboard();
    let pid = h.spawn_app(&[binary], &[("XDG_CURRENT_DESKTOP", "GNOME")]);
    let ((bus, frame), _) = h.wait_frame(pid);
    let a11y_c = a11y::connect(&h.a11y_address).unwrap();
    let active = || {
        !overview_active(&h).unwrap_or(true)
            && a11y::state(&a11y_c, &bus, &frame).is_ok_and(|s| s & a11y::STATE_ACTIVE != 0)
    };
    assert!(
        tap_until(&kb, ESCAPE, active),
        "{binary}: the window never became active\n{}",
        h.logs()
    );
    let title = a11y::name(&a11y_c, &bus, &frame).unwrap();
    let menus = h.path("shipped-menus");
    std::fs::create_dir_all(&menus).unwrap();
    let accels = configs_accels();
    h.spawn_daemon(
        "snake",
        &[env!("CARGO_BIN_EXE_snake")],
        &[
            ("SNAKE_SHIPPED_MENUS_DIR", menus.to_str().unwrap()),
            ("SNAKE_SHIPPED_ACCELS_DIR", &accels),
        ],
    );
    let c = h.session();
    let dbus = zbus::blocking::fdo::DBusProxy::new(&c).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !dbus.name_has_owner(SNAKE.try_into().unwrap()).unwrap() {
        assert!(
            Instant::now() < deadline,
            "snake never took its name\n{}",
            h.logs()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let owner = dbus
        .get_name_owner(app_id.try_into().unwrap())
        .map(|o| o.to_string())
        .unwrap_or_default();
    let (app_path, win_path) = match owner.is_empty() {
        true => (String::new(), String::new()),
        false => (object_path.to_string(), format!("{object_path}/window/1")),
    };
    let args: Args = (
        app_id.into(),
        title.clone(),
        7,
        pid,
        owner,
        String::new(),
        String::new(),
        app_path,
        win_path,
    );
    let other: Args = (
        "dev.zed.Zed".into(),
        "Zed".into(),
        8,
        0,
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    );
    let changed = menus_changed(&c);
    let mut samples = vec![];
    for i in 0..WARM + RUNS {
        refocus(&c, &changed, &other);
        let s = refocus(&c, &changed, &args);
        if i >= WARM {
            samples.push(s);
        }
    }
    eprintln!("== {app_id} {title:?}: refocus after another window, {RUNS} runs");
    row(
        "FocusChanged -> first reply",
        samples.iter().map(|s| s.first).collect(),
    );
    row(
        "-> MenusChanged (each)",
        samples.iter().flat_map(|s| s.signals.clone()).collect(),
    );
    row(
        "-> refetch reply (each)",
        samples.iter().flat_map(|s| s.refetches.clone()).collect(),
    );
    row(
        "-> last reply (enriched)",
        samples
            .iter()
            .map(|s| s.refetches.last().copied().unwrap_or(s.first))
            .collect(),
    );
    let counts: Vec<usize> = samples.iter().map(|s| s.signals.len()).collect();
    eprintln!("  updates per refocus: {counts:?}");
    let log = std::fs::read_to_string(h.path("snake.log")).unwrap_or_default();
    let keep = std::env::var("REFOCUS_TIMING_LOG")
        .ok()
        .filter(|p| !p.is_empty());
    if let Some(path) = keep {
        std::fs::write(format!("{path}.{app_id}.snake.log"), &log).unwrap();
    }
    drop(a11y_c);
    h.shutdown().unwrap();
}

#[test]
#[ignore = "headless gnome-shell; SNAKE_HEADLESS_TESTS=1"]
fn refocus_files() {
    if !enabled() {
        eprintln!("skipped: set SNAKE_HEADLESS_TESTS=1");
        return;
    }
    measure(
        "/usr/bin/nautilus",
        "org.gnome.Nautilus",
        "/org/gnome/Nautilus",
    );
}

#[test]
#[ignore = "headless gnome-shell; SNAKE_HEADLESS_TESTS=1"]
fn refocus_text_editor() {
    if !enabled() {
        eprintln!("skipped: set SNAKE_HEADLESS_TESTS=1");
        return;
    }
    measure(
        "/usr/bin/gnome-text-editor",
        "org.gnome.TextEditor",
        "/org/gnome/TextEditor",
    );
}
