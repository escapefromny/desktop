//! Opening the app's shortcuts dialog in the headless harness and reading
//! it. The app runs on a private session, system and a11y bus under a
//! headless gnome-shell (`crate::harness`), never on the desktop's.
//!
//! The app is found on the private session bus by its pid (an app that is
//! not unique owns no well-known name), its `org.gtk.Actions` at the
//! object path of its id must list `shortcuts`, and `Activate` opens the
//! dialog AdwApplication builds from the app's `shortcuts-dialog.ui`.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

use zbus::blocking::Connection;
use zbus::zvariant::Value;

use super::read::{find_dialog, read_dialog, Node, ShownSection, Tree};
use crate::harness::{a11y, Display, Harness};

/// How long the app gets to show a window.
const FRAME_LIMIT: Duration = Duration::from_secs(30);
/// How long its actions get to appear on the bus.
const ACTIONS_LIMIT: Duration = Duration::from_secs(10);
/// How long the dialog gets to open and settle.
const DIALOG_LIMIT: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(250);

/// Why a live read failed; each maps to an exit status (`super::run`).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The harness or the app did not come up.
    Harness(String),
    /// The app exports no `shortcuts` action.
    NoShortcuts(String),
    /// The dialog did not open or could not be read.
    Dialog(String),
    /// Teardown was not clean (a process left, an isolation problem, a
    /// new crash report); nothing read is used.
    Teardown(String),
}

/// Starts the harness, opens the dialog of the app `argv` runs, reads it,
/// and tears everything down. The read is returned only after a clean
/// teardown.
pub(crate) fn read(
    app_id: &str,
    argv: &[String],
    say: &mut dyn FnMut(&str),
) -> Result<Vec<ShownSection>, Failure> {
    let started = catch_unwind(|| Harness::start(Display::Shell));
    let mut h = match started {
        Ok(Some(h)) => h,
        Ok(None) => {
            return Err(Failure::Harness(
                "a program the harness needs is not installed".into(),
            ))
        }
        Err(_) => {
            return Err(Failure::Harness(
                "the harness did not start (see above)".into(),
            ))
        }
    };
    say(&format!("harness up in {}", h.dir.display()));
    let result = catch_unwind(AssertUnwindSafe(|| drive(&mut h, app_id, argv, say)))
        .unwrap_or_else(|_| Err(Failure::Harness("the harness failed (see above)".into())));
    let down = h.shutdown();
    match (result, down) {
        (_, Err(problems)) => Err(Failure::Teardown(problems)),
        (r, Ok(())) => {
            say("teardown clean: no process left, scratch removed, no new /var/crash report");
            r
        }
    }
}

fn drive(
    h: &mut Harness,
    app_id: &str,
    argv: &[String],
    say: &mut dyn FnMut(&str),
) -> Result<Vec<ShownSection>, Failure> {
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    // Untranslated titles (LANG=C.UTF-8 is in every child's environment);
    // some apps run only under GNOME.
    let pid = h
        .try_spawn_app(&args, &[("XDG_CURRENT_DESKTOP", "GNOME")])
        .map_err(|e| Failure::Harness(format!("spawning {argv:?}: {e}")))?;
    let ((bus, _frame), after) = h
        .try_wait_frame(pid, FRAME_LIMIT)
        .map_err(Failure::Harness)?;
    say(&format!(
        "app pid {pid} showed its window after {after:.1?}"
    ));
    let session = a11y::connect(&h.session_address)
        .map_err(|e| Failure::Harness(format!("private session bus: {e}")))?;
    let path = super::source::object_path(app_id);
    let (dest, actions) = actions_of(&session, pid, &path)?;
    check_actions(&actions, &path)?;
    session
        .call_method(
            Some(dest.as_str()),
            path.as_str(),
            Some("org.gtk.Actions"),
            "Activate",
            &(
                "shortcuts",
                Vec::<Value>::new(),
                std::collections::HashMap::<String, Value>::new(),
            ),
        )
        .map_err(|e| Failure::Dialog(format!("activating app.shortcuts: {e}")))?;
    say(&format!("activated app.shortcuts on {dest} {path}"));
    let root: Node = (bus, "/org/a11y/atspi/accessible/root".into());
    let shown = wait_dialog(&h.a11y_address, &root)
        .map_err(|e| Failure::Dialog(format!("{e}\n{}", h.logs())))?;
    say(&format!(
        "read {} sections, {} items",
        shown.len(),
        shown.iter().map(|s| s.items.len()).sum::<usize>()
    ));
    Ok(shown)
}

/// The app's connection on the private bus (matched by pid) that answers
/// `org.gtk.Actions.List` at `path`, and the list.
fn actions_of(
    session: &Connection,
    pid: u32,
    path: &str,
) -> Result<(String, Vec<String>), Failure> {
    let t0 = Instant::now();
    let mut last = String::from("no connection of the app on the bus");
    while t0.elapsed() < ACTIONS_LIMIT {
        for name in names_of(session, pid).unwrap_or_default() {
            let listed = session
                .call_method(
                    Some(name.as_str()),
                    path,
                    Some("org.gtk.Actions"),
                    "List",
                    &(),
                )
                .and_then(|m| m.body().deserialize::<Vec<String>>());
            match listed {
                Ok(list) => return Ok((name, list)),
                Err(e) => last = format!("{name}: {e}"),
            }
        }
        std::thread::sleep(POLL);
    }
    Err(Failure::NoShortcuts(format!(
        "the app exports no org.gtk.Actions at {path} ({last}); probe-accels needs an app that does"
    )))
}

/// The unique names on the bus whose connection belongs to `pid`.
fn names_of(session: &Connection, pid: u32) -> zbus::Result<Vec<String>> {
    let names: Vec<String> = session
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "ListNames",
            &(),
        )?
        .body()
        .deserialize()?;
    Ok(names
        .into_iter()
        .filter(|n| n.starts_with(':'))
        .filter(|n| a11y::pid_of(session, n).is_ok_and(|p| p == pid))
        .collect())
}

/// The app must export `shortcuts` (AdwApplication's action for its
/// shortcuts dialog); nothing else is tried in its place.
pub(crate) fn check_actions(actions: &[String], path: &str) -> Result<(), Failure> {
    if actions.iter().any(|a| a == "shortcuts") {
        return Ok(());
    }
    let mut list = actions.to_vec();
    list.sort();
    Err(Failure::NoShortcuts(format!(
        "the app exports no `shortcuts` action at {path} (it exports: {}); probe-accels reads only the dialog AdwApplication opens for app.shortcuts",
        if list.is_empty() { "none".to_string() } else { list.join(", ") }
    )))
}

/// Polls until the dialog is open and two reads in a row agree.
fn wait_dialog(a11y_address: &str, root: &Node) -> Result<Vec<ShownSection>, String> {
    let t0 = Instant::now();
    let mut last: Option<Vec<ShownSection>> = None;
    let mut state = String::from("the dialog never opened");
    while t0.elapsed() < DIALOG_LIMIT {
        std::thread::sleep(POLL);
        let c = match a11y::connect(a11y_address) {
            Ok(c) => c,
            Err(e) => {
                state = format!("a11y bus: {e}");
                continue;
            }
        };
        let tree = Live(&c);
        let read = find_dialog(&tree, root).and_then(|d| match d {
            Some(d) => read_dialog(&tree, &d).map(Some),
            None => Ok(None),
        });
        match read {
            Ok(Some(sections)) if !sections.is_empty() => {
                if last.as_ref() == Some(&sections) {
                    return Ok(sections);
                }
                state = format!("{} sections, still settling", sections.len());
                last = Some(sections);
            }
            Ok(_) => {}
            // Accessibles come and go while the dialog is built: retry.
            Err(e) => state = e,
        }
    }
    Err(format!("{state} after {DIALOG_LIMIT:?}"))
}

/// The tree over the private a11y bus.
struct Live<'a>(&'a Connection);

impl Tree for Live<'_> {
    fn role(&self, n: &Node) -> Result<u32, String> {
        a11y::role(self.0, &n.0, &n.1).map_err(|e| e.to_string())
    }

    fn name(&self, n: &Node) -> Result<String, String> {
        a11y::name(self.0, &n.0, &n.1).map_err(|e| e.to_string())
    }

    fn children(&self, n: &Node) -> Result<Vec<Node>, String> {
        a11y::children(self.0, &n.0, &n.1).map_err(|e| e.to_string())
    }
}
