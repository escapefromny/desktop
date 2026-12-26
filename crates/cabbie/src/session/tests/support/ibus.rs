//! A fake IBus: a connection owning `org.freedesktop.IBus` on the private
//! bus, as `ibus-daemon` owns it on a session bus; and what the engine
//! was told about it.

use std::sync::mpsc;
use std::time::Instant;

use cabbie_devices::daemon::{Control, EngineRemapper, Event};
use zbus::blocking::Connection;

use super::bus::PrivateBus;
use super::rig::Rig;
use super::signals::TIMEOUT;
use crate::session::ibus::IBUS_NAME;

/// A connection that owns [`IBUS_NAME`] until it is dropped.
pub fn own(bus: &PrivateBus) -> Connection {
    bus.bus()
        .builder()
        .unwrap()
        .name(IBUS_NAME)
        .unwrap()
        .build()
        .unwrap()
}

impl Rig {
    /// IBus starts: the fake takes the name.
    pub fn start_ibus(&mut self) {
        assert!(self.ibus.is_none(), "the fake IBus already runs");
        self.ibus = Some(own(&self.bus));
    }

    /// IBus stops: the fake releases the name and disconnects.
    pub fn stop_ibus(&mut self) {
        let conn = self.ibus.take().expect("the fake IBus runs");
        conn.release_name(IBUS_NAME).unwrap();
        drop(conn);
    }

    /// What the engine was last told about IBus.
    pub fn engine_ibus(&self) -> bool {
        let (tx, rx) = mpsc::channel();
        let ask = Control::Run(Box::new(move |e: &mut EngineRemapper, _| {
            tx.send(e.engine().ibus_running()).unwrap();
        }));
        self.tx.send(Event::Control(ask)).unwrap();
        rx.recv_timeout(TIMEOUT).unwrap()
    }

    /// Waits until the engine has been told `running`; the change reaches
    /// it from `cabbie-ibus`, after the bus signals it.
    pub fn await_ibus(&mut self, running: bool) {
        let deadline = Instant::now() + TIMEOUT;
        while self.engine_ibus() != running {
            assert!(
                Instant::now() < deadline,
                "the engine never heard that IBus {}",
                if running { "runs" } else { "stopped" }
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        self.settle();
    }
}
