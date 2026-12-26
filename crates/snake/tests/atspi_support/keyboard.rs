//! A virtual keyboard on the headless gnome-shell, through mutter's
//! org.gnome.Mutter.RemoteDesktop on the harness's private session bus.
//!
//! Without an input device the headless compositor never gives a window
//! the keyboard: GTK4 then reports no window ACTIVE and no widget FOCUSED.
//! Starting a RemoteDesktop session adds virtual devices to the headless
//! seat, and keys can be sent. At startup the shell holds the keyboard
//! itself (a window reported active=True then False); Escape hands it to
//! the focused window. Super opens the overview, a shell surface that takes
//! the keyboard the way a shell menu does.
//!
//! This only ever talks to the harness's own gnome-shell (the private
//! session bus); it cannot reach the desktop's compositor.

use std::time::{Duration, Instant};

use zbus::blocking::Connection;
use zbus::zvariant::OwnedObjectPath;

use super::Harness;

const RD: &str = "org.gnome.Mutter.RemoteDesktop";
const SESSION: &str = "org.gnome.Mutter.RemoteDesktop.Session";

pub const ESCAPE: u32 = 0xff1b;
pub const SUPER: u32 = 0xffeb;

pub struct Keyboard {
    conn: Connection,
    session: String,
}

impl Harness {
    /// A started RemoteDesktop session on this harness's shell (waits up
    /// to 10 s for mutter to own the name).
    pub fn keyboard(&self) -> Keyboard {
        let conn = self.session();
        let t0 = Instant::now();
        let session: OwnedObjectPath = loop {
            match conn.call_method(
                Some(RD),
                "/org/gnome/Mutter/RemoteDesktop",
                Some(RD),
                "CreateSession",
                &(),
            ) {
                Ok(m) => break m.body().deserialize().expect("session path"),
                Err(e) if t0.elapsed() > Duration::from_secs(10) => {
                    panic!("RemoteDesktop: {e}\n{}", self.logs())
                }
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        };
        let session = session.as_str().to_string();
        conn.call_method(Some(RD), session.as_str(), Some(SESSION), "Start", &())
            .expect("RemoteDesktop session start");
        Keyboard { conn, session }
    }
}

impl Keyboard {
    /// Presses and releases one key (an X keysym).
    pub fn tap(&self, keysym: u32) {
        for pressed in [true, false] {
            self.conn
                .call_method(
                    Some(RD),
                    self.session.as_str(),
                    Some(SESSION),
                    "NotifyKeyboardKeysym",
                    &(keysym, pressed),
                )
                .expect("key");
        }
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        let _ = self
            .conn
            .call_method(Some(RD), self.session.as_str(), Some(SESSION), "Stop", &());
    }
}
