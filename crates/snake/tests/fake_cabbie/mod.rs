//! A fake cabbie for the C1 bus tests: com.escapefromny.cabbie1 at
//! /com/escapefromny/cabbie on the tests' private bus, with DisplayChords
//! (or without it, as an older cabbie), Status and StatusChanged. It
//! records every DisplayChords call.
#![allow(dead_code)]

pub mod setup;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use zbus::blocking::{connection, Connection};
use zbus::interface;
use zbus::zvariant::{OwnedValue, Value};

pub const CABBIE: &str = "com.escapefromny.cabbie";
pub const CABBIE_PATH: &str = "/com/escapefromny/cabbie";
pub const CABBIE_IFACE: &str = "com.escapefromny.cabbie1";

/// How DisplayChords answers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reply {
    /// One chord per accelerator, from the table ("" when not in it).
    Chords,
    /// org.freedesktop.DBus.Error.Failed.
    Error,
    /// One chord too many.
    WrongLength,
}

#[derive(Debug)]
pub struct Shared {
    pub table: HashMap<String, String>,
    /// None: Status has no keymap_generation.
    pub generation: Option<u64>,
    pub reply: Reply,
    /// How long DisplayChords takes to answer.
    pub delay_ms: u64,
    /// Every DisplayChords call: (app_id, wm_class, accels).
    pub calls: Vec<(String, String, Vec<String>)>,
}

type State = Arc<Mutex<Shared>>;

struct Cabbie(State);

fn status(state: &State) -> HashMap<String, OwnedValue> {
    let mut out = HashMap::from([(
        "enabled".to_string(),
        OwnedValue::try_from(Value::from(true)).unwrap(),
    )]);
    if let Some(g) = state.lock().unwrap().generation {
        out.insert(
            "keymap_generation".into(),
            OwnedValue::try_from(Value::from(g)).unwrap(),
        );
    }
    out
}

#[interface(name = "com.escapefromny.cabbie1")]
impl Cabbie {
    async fn display_chords(
        &self,
        app_id: String,
        wm_class: String,
        accels: Vec<String>,
    ) -> zbus::fdo::Result<Vec<String>> {
        let (delay, reply, mut chords) = {
            let mut s = self.0.lock().unwrap();
            s.calls.push((app_id, wm_class, accels.clone()));
            let chords: Vec<String> = accels
                .iter()
                .map(|a| s.table.get(a).cloned().unwrap_or_default())
                .collect();
            (s.delay_ms, s.reply, chords)
        };
        // Slow without blocking the connection: cabbie can still release
        // its name or answer Status meanwhile.
        async_io::Timer::after(Duration::from_millis(delay)).await;
        match reply {
            Reply::Chords => Ok(chords),
            Reply::Error => Err(zbus::fdo::Error::Failed("no chords today".into())),
            Reply::WrongLength => {
                chords.push("Cmd-X".into());
                Ok(chords)
            }
        }
    }

    fn status(&self) -> HashMap<String, OwnedValue> {
        status(&self.0)
    }

    #[zbus(signal)]
    async fn status_changed(emitter: &zbus::object_server::SignalEmitter<'_>) -> zbus::Result<()>;
}

/// An older cabbie: Status and StatusChanged, no DisplayChords.
struct OldCabbie(State);

#[interface(name = "com.escapefromny.cabbie1")]
impl OldCabbie {
    fn status(&self) -> HashMap<String, OwnedValue> {
        status(&self.0)
    }
}

pub struct FakeCabbie {
    pub conn: Connection,
    pub state: State,
}

impl FakeCabbie {
    /// A cabbie with DisplayChords mapping `table`, at keymap generation
    /// `generation`.
    pub fn new(address: &str, table: &[(&str, &str)], generation: Option<u64>) -> Self {
        let state = shared(table, generation);
        let conn = serve(address, Cabbie(state.clone()));
        FakeCabbie { conn, state }
    }

    /// A cabbie from before DisplayChords.
    pub fn old(address: &str, generation: Option<u64>) -> Self {
        let state = shared(&[], generation);
        let conn = serve(address, OldCabbie(state.clone()));
        FakeCabbie { conn, state }
    }

    pub fn set(&self, f: impl FnOnce(&mut Shared)) {
        f(&mut self.state.lock().unwrap());
    }

    pub fn calls(&self) -> Vec<(String, String, Vec<String>)> {
        self.state.lock().unwrap().calls.clone()
    }

    /// Emits StatusChanged, as cabbie does on any change of its Status.
    pub fn status_changed(&self) {
        self.conn
            .emit_signal(
                None::<&str>,
                CABBIE_PATH,
                CABBIE_IFACE,
                "StatusChanged",
                &(),
            )
            .unwrap();
    }

    /// Gives up the name: cabbie vanishes from the bus.
    pub fn vanish(&self) {
        self.conn.release_name(CABBIE).unwrap();
    }
}

fn shared(table: &[(&str, &str)], generation: Option<u64>) -> State {
    Arc::new(Mutex::new(Shared {
        table: table
            .iter()
            .map(|(a, c)| (a.to_string(), c.to_string()))
            .collect(),
        generation,
        reply: Reply::Chords,
        delay_ms: 0,
        calls: vec![],
    }))
}

fn serve(address: &str, iface: impl zbus::object_server::Interface) -> Connection {
    connection::Builder::address(address)
        .unwrap()
        .serve_at(CABBIE_PATH, iface)
        .unwrap()
        .name(CABBIE)
        .unwrap()
        .build()
        .unwrap()
}
