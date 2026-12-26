//! Counting `StatusChanged` signals without sleeping.
//!
//! The listener matches every signal on cabbie's interface. After an
//! action, the test client emits a `Marker` signal of its own. The service
//! sends any `StatusChanged` before its method reply, and the bus delivers
//! in the order it receives, so every signal the action caused arrives
//! before the marker. Counting up to the marker is exact; the timeout only
//! bounds a failing test.

use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use cabbie_dbus::{INTERFACE, OBJECT_PATH};
use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;

use super::bus::Bus;

const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub struct Signals {
    rx: Receiver<(String, Option<u32>)>,
    marker: Connection,
    next: u32,
}

impl Signals {
    /// Starts listening on `bus`. The match is in place when this returns.
    pub fn listen(bus: &Bus) -> Signals {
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
        Signals {
            rx,
            marker: bus.connect(),
            next: 0,
        }
    }

    /// Runs `action`, a method call answered by the service, then returns
    /// how many `StatusChanged` it caused.
    pub fn count(&mut self, action: impl FnOnce()) -> usize {
        let marker = self.marker.clone();
        self.count_via(&marker, action)
    }

    /// Runs `action`, then sends the marker on `conn`. For a signal sent
    /// without a method round trip (`ServiceHandle::refresh`), `conn` must
    /// be the service's own connection, whose messages the bus receives in
    /// order.
    pub fn count_via(&mut self, conn: &Connection, action: impl FnOnce()) -> usize {
        action();
        self.next += 1;
        let id = self.next;
        conn.emit_signal(None::<&str>, OBJECT_PATH, INTERFACE, "Marker", &id)
            .unwrap();
        let mut count = 0;
        loop {
            let (member, got) = self
                .rx
                .recv_timeout(TIMEOUT)
                .expect("marker signal never arrived");
            match member.as_str() {
                "StatusChanged" => count += 1,
                "Marker" if got == Some(id) => return count,
                "Marker" => {}
                other => panic!("unexpected signal {other}"),
            }
        }
    }
}
