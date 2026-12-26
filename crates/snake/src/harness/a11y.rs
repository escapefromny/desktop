//! Blocking AT-SPI helpers for readiness checks, independent of the code
//! under test: the a11y bus address, an app's frame by pid, and the
//! (read-only) org.a11y.Status flags.

use std::time::{Duration, Instant};

use zbus::blocking::{connection, Connection};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

pub const ROLE_FRAME: u32 = 23;
const REGISTRY: &str = "org.a11y.atspi.Registry";
const ROOT: &str = "/org/a11y/atspi/accessible/root";
const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";

pub fn connect(address: &str) -> zbus::Result<Connection> {
    connection::Builder::address(address)?
        .method_timeout(Duration::from_secs(3))
        .build()
}

/// `org.a11y.Bus.GetAddress` on the private session bus.
pub fn a11y_address(session: &Connection) -> zbus::Result<String> {
    let m = session.call_method(
        Some("org.a11y.Bus"),
        "/org/a11y/bus",
        Some("org.a11y.Bus"),
        "GetAddress",
        &(),
    )?;
    m.body().deserialize()
}

/// Reads one `org.a11y.Status` property (never sets it).
pub fn status(session: &Connection, prop: &str) -> zbus::Result<bool> {
    let m = session.call_method(
        Some("org.a11y.Bus"),
        "/org/a11y/bus",
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &("org.a11y.Status", prop),
    )?;
    let v: OwnedValue = m.body().deserialize()?;
    Ok(bool::try_from(v)?)
}

pub fn children(c: &Connection, bus: &str, path: &str) -> zbus::Result<Vec<(String, String)>> {
    let m = c.call_method(Some(bus), path, Some(ACCESSIBLE), "GetChildren", &())?;
    let v: Vec<(String, OwnedObjectPath)> = m.body().deserialize()?;
    Ok(v.into_iter()
        .map(|(b, p)| (b, p.as_str().to_string()))
        .collect())
}

pub fn role(c: &Connection, bus: &str, path: &str) -> zbus::Result<u32> {
    c.call_method(Some(bus), path, Some(ACCESSIBLE), "GetRole", &())?
        .body()
        .deserialize()
}

pub fn pid_of(c: &Connection, bus: &str) -> zbus::Result<u32> {
    c.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "GetConnectionUnixProcessID",
        &(bus,),
    )?
    .body()
    .deserialize()
}

/// One try: the frame (bus name, path) of the app whose a11y connection
/// belongs to `pid`.
pub fn frame_of(c: &Connection, pid: u32) -> zbus::Result<Option<(String, String)>> {
    for (bus, path) in children(c, REGISTRY, ROOT)? {
        if pid_of(c, &bus)? != pid {
            continue;
        }
        for (kb, kp) in children(c, &bus, &path)? {
            if role(c, &kb, &kp)? == ROLE_FRAME {
                return Ok(Some((kb, kp)));
            }
        }
    }
    Ok(None)
}

/// `Accessible.GetState`, the two words packed into one.
pub fn state(c: &Connection, bus: &str, path: &str) -> zbus::Result<u64> {
    let w: Vec<u32> = c
        .call_method(Some(bus), path, Some(ACCESSIBLE), "GetState", &())?
        .body()
        .deserialize()?;
    Ok(u64::from(w.first().copied().unwrap_or(0))
        | (u64::from(w.get(1).copied().unwrap_or(0)) << 32))
}

pub const STATE_ACTIVE: u64 = 1 << 1;
pub const STATE_FOCUSED: u64 = 1 << 12;

/// The nodes under `root` (itself included) that report FOCUSED, read
/// independently of the code under test.
pub fn focused_under(c: &Connection, bus: &str, root: &str) -> zbus::Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    let mut stack = vec![(bus.to_string(), root.to_string())];
    while let Some((b, p)) = stack.pop() {
        if state(c, &b, &p)? & STATE_FOCUSED != 0 {
            out.push((b.clone(), p.clone()));
        }
        stack.extend(children(c, &b, &p)?);
    }
    Ok(out)
}

/// The `Accessible.Name` of every application on the registry, with the
/// pid of its connection.
pub fn apps(c: &Connection) -> zbus::Result<Vec<(String, u32)>> {
    let mut out = Vec::new();
    for (bus, path) in children(c, REGISTRY, ROOT)? {
        out.push((name(c, &bus, &path)?, pid_of(c, &bus)?));
    }
    Ok(out)
}

/// A node's `Accessible.Name` (a frame's is its window title).
pub fn name(c: &Connection, bus: &str, path: &str) -> zbus::Result<String> {
    let m = c.call_method(
        Some(bus),
        path,
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &(ACCESSIBLE, "Name"),
    )?;
    let v: OwnedValue = m.body().deserialize()?;
    Ok(String::try_from(v)?)
}

/// Polls every 100 ms until the app's frame is on the registry. Errors
/// while the app is half registered mean "retry". Returns the frame and
/// how long it took, or the last state seen.
pub fn wait_frame(
    a11y: &str,
    pid: u32,
    limit: Duration,
) -> Result<((String, String), Duration), String> {
    let t0 = Instant::now();
    let mut last = String::from("never connected");
    while t0.elapsed() < limit {
        match connect(a11y) {
            Ok(c) => loop {
                match frame_of(&c, pid) {
                    Ok(Some(f)) => return Ok((f, t0.elapsed())),
                    Ok(None) => last = "no frame yet".into(),
                    Err(e) => last = e.to_string(),
                }
                if t0.elapsed() >= limit {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            },
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(last)
}
