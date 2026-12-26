//! `cabbie context` (keys.md, Lifecycle): asks the running daemon for its
//! `Status()` over D-Bus and prints the context report the diagnostics
//! double tap shows, then the rest of what the daemon reports.
//!
//! No key triggered it, so the report's device and keyboard type are
//! `none`; every device the daemon knows, with its type, follows.

use std::fmt::Write as _;
use std::io::Write;
use std::time::Duration;

use cabbie_dbus::status::{Dict, Report};
use cabbie_dbus::{BUS_NAME, INTERFACE, OBJECT_PATH, Status};

use crate::session::Bus;

/// How long to wait for the daemon's reply.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);

/// The bus's errors for a name nobody owns.
const NOT_RUNNING: [&str; 2] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
];

/// Prints the running daemon's context to `out` and returns 0, or the
/// reason it cannot to `err` and returns 1.
pub fn run(bus: &Bus, out: &mut impl Write, err: &mut impl Write) -> u8 {
    match query(bus) {
        Ok(status) => {
            let _ = write!(out, "{}", render(&status));
            0
        }
        Err(e) => {
            let _ = writeln!(err, "cabbie context: {e}");
            1
        }
    }
}

fn query(bus: &Bus) -> Result<Status, String> {
    status(bus)?.ok_or_else(|| "cabbie is not running".to_owned())
}

/// The running daemon's `Status()` on `bus`, `None` when no cabbie owns
/// the name, or why it could not be read.
pub fn status(bus: &Bus) -> Result<Option<Status>, String> {
    let Some(dict) = status_dict(bus)? else {
        return Ok(None);
    };
    Status::from_dict(&dict)
        .map(Some)
        .map_err(|e| bad_reply(&e))
}

fn bad_reply(e: &dyn std::fmt::Display) -> String {
    format!("cannot read the Status() reply: {e}")
}

/// The running daemon's `Status()` reply on `bus`, undecoded, `None` when
/// no cabbie owns the name, or why it could not be had. Read-only:
/// `Status()` changes nothing.
pub fn status_dict(bus: &Bus) -> Result<Option<Dict>, String> {
    let conn = bus
        .builder()
        .and_then(|b| b.method_timeout(ANSWER_TIMEOUT).build())
        .map_err(|e| format!("cannot connect to the session bus: {e}"))?;
    let reply = match conn.call_method(Some(BUS_NAME), OBJECT_PATH, Some(INTERFACE), "Status", &())
    {
        Ok(reply) => reply,
        Err(zbus::Error::MethodError(name, _, _)) if NOT_RUNNING.contains(&name.as_str()) => {
            return Ok(None);
        }
        Err(e) => return Err(format!("Status() failed: {e}")),
    };
    reply
        .body()
        .deserialize()
        .map(Some)
        .map_err(|e| bad_reply(&e))
}

fn yes_no(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// What an empty desktop or distro shows as: the daemon did not detect
/// one (or is too old to report it).
const UNKNOWN: &str = "(unknown)";

fn or_unknown(name: &str) -> &str {
    if name.is_empty() { UNKNOWN } else { name }
}

/// The report, then one `label: value` line each for the rest, then the
/// devices, one per line.
pub fn render(status: &Status) -> String {
    let e = &status.engine;
    let mut s = Report::new(status, None).to_string();
    let error = status.config_error.as_deref().unwrap_or("none");
    let version = e
        .desktop_version
        .map_or_else(|| "none".to_owned(), |v| v.to_string());
    let _ = write!(
        s,
        "\nenabled: {}\nscreen_focus: {}\nconfig_error: {error}\nversion: {}\n\
         desktop: {}\ndistro: {}\ndesktop_version: {version}\n\
         keymap_generation: {}\n",
        yes_no(e.enabled),
        yes_no(e.screen_focus),
        status.version,
        or_unknown(&e.desktop),
        or_unknown(&e.distro),
        e.keymap_generation,
    );
    if e.devices.is_empty() {
        s.push_str("devices: none\n");
        return s;
    }
    s.push_str("devices:\n");
    for d in &e.devices {
        let _ = writeln!(
            s,
            "  {}: {}, kbtype {}, {}, id {}",
            d.name,
            d.class.name(),
            d.kbtype.map_or("none", |k| k.name()),
            if d.grabbed { "grabbed" } else { "not grabbed" },
            d.id,
        );
    }
    s
}
