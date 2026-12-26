//! The threads that talk to NetworkManager: one hears that something changed,
//! one reads what, and one does what is wished for.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use async_channel::Receiver;
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedObjectPath, Value};

use super::join::{self, Failed};
use super::view::{self, Saved, DEVICE, NM, ROOT, WIRELESS};
use super::Wish;
use crate::log;
use crate::net::{wired, Net};
use crate::nudge::{self, Nudge};
use crate::props::get;

/// The network that was not joined, and why.
type Trouble = Arc<Mutex<Option<(Vec<u8>, String)>>>;

fn set(trouble: &Trouble, to: Option<(Vec<u8>, String)>) {
    *trouble.lock().unwrap_or_else(PoisonError::into_inner) = to;
}

/// Tells `tell` of the network now and whenever it changes, until it returns false,
/// and does what is wished for. `connect` connects to the system's bus.
pub fn start(
    connect: impl Fn() -> zbus::Result<Connection>, wishes: Receiver<Wish>, tell: impl Fn(Net) -> bool + Send + 'static,
) -> zbus::Result<()> {
    let (ears, eyes, hands) = (connect()?, connect()?, connect()?);
    let (trouble, stale) = (Trouble::default(), Arc::new(Mutex::new(false)));
    let (nudge, nudged) = nudge::listen(&ears, NM, {
        let stale = stale.clone();
        move |message| {
            if message.header().interface().is_some_and(|i| i.starts_with(view::SAVED)) {
                *stale.lock().unwrap_or_else(PoisonError::into_inner) = true;
            }
        }
    })?;
    std::thread::spawn({
        let trouble = trouble.clone();
        move || {
            // Heard on for as long as it is read.
            let _ears = ears;
            read(&eyes, &nudged, &trouble, &stale, &tell);
        }
    });
    std::thread::spawn(move || obey(&hands, &wishes, &trouble, &nudge));
    Ok(())
}

fn read(bus: &Connection, nudged: &Receiver<()>, trouble: &Trouble, stale: &Mutex<bool>, tell: &impl Fn(Net) -> bool) {
    let mut saved = Saved::default();
    loop {
        if std::mem::take(&mut *stale.lock().unwrap_or_else(PoisonError::into_inner)) {
            saved.forget();
        }
        // An error is NetworkManager not running, which is no network.
        let net = view::objects(bus).map(|objects| {
            saved.learn(bus, &objects);
            let wifi = view::wifi(&objects, &saved, trouble.lock().unwrap_or_else(PoisonError::into_inner).as_ref());
            wired::net(&objects, wifi)
        });
        // Even if it is what was told last: the bar may have foreseen something
        // else, which was then refused.
        if !tell(net.unwrap_or_default()) {
            return;
        }
        if !nudge::wait(nudged) {
            return;
        }
    }
}

fn obey(bus: &Connection, wishes: &Receiver<Wish>, trouble: &Trouble, nudge: &Nudge) {
    // Joining takes long, so it has its own thread. A later one, or leaving,
    // makes an earlier one unwanted.
    let turn = Arc::new(AtomicU64::new(0));
    while let Ok(wish) = wishes.recv_blocking() {
        if let Wish::Join { ssid, password } = wish {
            let mine = turn.fetch_add(1, Ordering::SeqCst) + 1;
            let (bus, turn, trouble, nudge) = (bus.clone(), turn.clone(), trouble.clone(), nudge.clone());
            set(&trouble, None);
            std::thread::spawn(move || {
                let why = match join::join(&bus, &ssid, password.as_ref(), || turn.load(Ordering::SeqCst) == mine) {
                    Ok(Ok(()) | Err(Failed::Dropped)) => return,
                    Ok(Err(Failed::Because(why))) => why,
                    Err(e) => {
                        log::line(format_args!("joining a network failed: {e}"));
                        "Couldn’t Join"
                    }
                };
                set(&trouble, Some((ssid, why.into())));
                let _ = nudge.try_send(());
            });
            continue;
        }
        if wish != Wish::Scan {
            turn.fetch_add(1, Ordering::SeqCst);
        }
        if let Err(e) = grant(bus, &wish) {
            // Scanning is refused when the last one was just now.
            if wish != Wish::Scan {
                log::line(format_args!("{wish:?} failed: {e}"));
                // What was foreseen did not come true.
                let _ = nudge.try_send(());
            }
        }
    }
}

fn grant(bus: &Connection, wish: &Wish) -> zbus::Result<()> {
    if let Wish::On(on) = wish {
        let to = (NM, "WirelessEnabled", Value::from(*on));
        return bus.call_method(Some(NM), ROOT, Some("org.freedesktop.DBus.Properties"), "Set", &to).map(drop);
    }
    let objects = view::objects(bus)?;
    let Some((path, card)) = view::card(&objects) else { return Ok(()) };
    if *wish == Wish::Scan {
        let how: HashMap<&str, Value<'_>> = HashMap::new();
        return bus.call_method(Some(NM), path, Some(WIRELESS), "RequestScan", &(how,)).map(drop);
    }
    match card.get(DEVICE).and_then(|d| get::<OwnedObjectPath>(d, "ActiveConnection")).filter(|a| a.as_str() != "/") {
        Some(active) => bus.call_method(Some(NM), ROOT, Some(NM), "DeactivateConnection", &active).map(drop),
        None => Ok(()),
    }
}
