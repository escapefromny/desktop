//! A1-18: waiting until a window under the headless shell really has the
//! keyboard, and saying why when it does not. The shell starts in its
//! overview (GTK reports nothing FOCUSED while it is up) and may open it
//! after the window first got the keyboard, so "the frame was ACTIVE once"
//! is not enough: the window must hold the keyboard, with GTK's focus on
//! its text view, over consecutive polls.

use std::time::{Duration, Instant};

use zbus::zvariant::OwnedValue;

use super::keyboard::{Keyboard, ESCAPE};
use super::{a11y, Harness};

/// How long the settled state must hold, polled every `POLL`.
pub const HOLD: Duration = Duration::from_millis(300);
const POLL: Duration = Duration::from_millis(25);
/// How long one Escape tap gets to settle before the next.
const PER_TAP: Duration = Duration::from_secs(2);
/// AT-SPI role TEXT.
const ROLE_TEXT: u32 = 61;

/// `org.gnome.Shell.OverviewActive`, read on the harness's private session
/// bus (the headless shell's; never the desktop's).
pub fn overview_active(h: &Harness) -> zbus::Result<bool> {
    let m = h.session().call_method(
        Some("org.gnome.Shell"),
        "/org/gnome/Shell",
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &("org.gnome.Shell", "OverviewActive"),
    )?;
    let v: OwnedValue = m.body().deserialize()?;
    Ok(bool::try_from(v)?)
}

/// The overview is closed, `frame` is ACTIVE, and exactly one node under
/// it is FOCUSED, of role TEXT.
fn settled(h: &Harness, c: &zbus::blocking::Connection, bus: &str, frame: &str) -> bool {
    let overview = overview_active(h).unwrap_or(true);
    let active = a11y::state(c, bus, frame).is_ok_and(|s| s & a11y::STATE_ACTIVE != 0);
    if overview || !active {
        return false;
    }
    match a11y::focused_under(c, bus, frame).as_deref() {
        Ok([(b, p)]) => a11y::role(c, b, p).is_ok_and(|r| r == ROLE_TEXT),
        _ => false,
    }
}

/// Taps Escape until the window is settled (see `settled`) for `HOLD` of
/// consecutive polls; taps again whenever it was not settled within
/// `PER_TAP` or stopped being settled (the overview came back). Gives up
/// after `limit` with `diagnose`'s report.
pub fn settle_focus(
    h: &Harness,
    kb: &Keyboard,
    bus: &str,
    frame: &str,
    limit: Duration,
    lines: impl Fn() -> Vec<String>,
) -> Result<(), String> {
    let c = a11y::connect(&h.a11y_address).map_err(|e| format!("a11y bus: {e}"))?;
    let t0 = Instant::now();
    let mut taps = 0;
    while t0.elapsed() < limit {
        kb.tap(ESCAPE);
        taps += 1;
        let tap = Instant::now();
        let mut since: Option<Instant> = None;
        while tap.elapsed() < PER_TAP {
            if settled(h, &c, bus, frame) {
                let s = *since.get_or_insert_with(Instant::now);
                if s.elapsed() >= HOLD {
                    eprintln!(
                        "[settle] settled after {:?}, {taps} Escape taps",
                        t0.elapsed()
                    );
                    return Ok(());
                }
            } else if since.is_some() {
                eprintln!(
                    "[settle] lost after {:?}: {}",
                    t0.elapsed(),
                    diagnose(h, bus, frame, &lines())
                );
                break;
            }
            std::thread::sleep(POLL);
        }
    }
    Err(format!(
        "window never settled in {limit:?} ({taps} Escape taps): {}",
        diagnose(h, bus, frame, &lines())
    ))
}

/// The shell's overview, the frame's state, what GTK reports FOCUSED
/// under the frame (with roles), and the app's output lines.
pub fn diagnose(h: &Harness, bus: &str, frame: &str, lines: &[String]) -> String {
    let overview = overview_active(h);
    let Ok(c) = a11y::connect(&h.a11y_address) else {
        return format!("OverviewActive {overview:?}; a11y bus unreachable; lines {lines:?}");
    };
    let state = a11y::state(&c, bus, frame);
    let focused: Vec<String> = match a11y::focused_under(&c, bus, frame) {
        Ok(nodes) => nodes
            .iter()
            .map(|(b, p)| format!("{b}{p} (role {:?})", a11y::role(&c, b, p).ok()))
            .collect(),
        Err(e) => vec![format!("error {e}")],
    };
    format!(
        "OverviewActive {overview:?}; frame state {:?} (ACTIVE {:?}); FOCUSED under the frame {focused:?}; lines {lines:?}",
        state.as_ref().map(|s| format!("{s:#x}")),
        state.as_ref().map(|s| s & a11y::STATE_ACTIVE != 0),
    )
}

/// Taps `key` until `ready` (3 tries, 2 s each).
pub fn tap_until(kb: &Keyboard, key: u32, mut ready: impl FnMut() -> bool) -> bool {
    for _ in 0..3 {
        kb.tap(key);
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(2) {
            if ready() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    ready()
}
