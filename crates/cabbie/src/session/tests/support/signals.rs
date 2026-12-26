//! Counting `StatusChanged` without sleeping.
//!
//! Once the session has settled, the service's own connection emits a
//! `Marker` signal. The bus delivers one sender's messages in order, so
//! every `StatusChanged` sent before it (from a method call or from the
//! announcer) arrives before the marker.

use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use cabbie_dbus::{INTERFACE, OBJECT_PATH};
use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;

use super::bus::PrivateBus;

pub const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub struct Signals {
    rx: Receiver<(String, Option<u32>)>,
    next: u32,
}

impl Signals {
    /// Starts listening on `bus`; the match is in place when this returns.
    pub fn listen(bus: &PrivateBus) -> Signals {
        let listener = bus.connect();
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .interface(INTERFACE)
            .unwrap()
            .build();
        let messages = MessageIterator::for_match_rule(rule, &listener, None).unwrap();
        let (tx, rx) = channel();
        thread::spawn(move || {
            let _listener = listener;
            for msg in messages {
                let Ok(msg) = msg else { break };
                let header = msg.header();
                let member = header.member().map(|m| m.to_string()).unwrap_or_default();
                let id = (member == "Marker")
                    .then(|| msg.body().deserialize::<u32>().ok())
                    .flatten();
                if tx.send((member, id)).is_err() {
                    break;
                }
            }
        });
        Signals { rx, next: 0 }
    }

    /// Runs `action`, then returns how many `StatusChanged` arrived before
    /// a marker sent on `conn` (the service's own connection).
    pub fn count_via(&mut self, conn: &Connection, action: impl FnOnce()) -> usize {
        action();
        self.next += 1;
        let id = self.next;
        conn.emit_signal(None::<&str>, OBJECT_PATH, INTERFACE, "Marker", &id)
            .unwrap();
        let mut count = 0;
        loop {
            match self.recv() {
                (m, _) if m == "StatusChanged" => count += 1,
                (m, Some(got)) if m == "Marker" && got == id => return count,
                _ => {}
            }
        }
    }

    /// Waits for the next `StatusChanged`, skipping markers.
    pub fn next(&mut self) {
        while self.recv().0 != "StatusChanged" {}
    }

    fn recv(&self) -> (String, Option<u32>) {
        self.rx
            .recv_timeout(TIMEOUT)
            .expect("the expected signal never arrived")
    }
}
