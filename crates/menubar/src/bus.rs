//! The two threads that talk D-Bus: one listens for focus (`focus`), one asks
//! snake for menus and runs items. Neither holds up the UI.
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_channel::{Receiver, Sender};
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;

use crate::focus::{Args, Focus, Shown};
use crate::{log, power, run};
use crate::queue::latest;
use crate::wire::{self, Item};

const SNAKE: &str = "com.escapefromny.snake";
const PATH: &str = "/com/escapefromny/snake";
/// Times to ask again when the bar's own focus got in between.
const TRIES: usize = 3;

#[derive(Clone, Debug)]
pub enum Ask {
    /// The items of submenu `id`.
    Open { ticket: u64, id: String },
    /// Run an item that submenu `menu` offered.
    Activate { menu: String, id: String, action: String },
    PowerMode(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Shown(Shown),
    /// The answer to `Ask::Open`, or None if there was none.
    Items { ticket: u64, items: Option<Vec<Item>> },
    /// An item that snake cannot run: these keys do it, in this window.
    Keys { window: u32, keys: String },
}

type Shared = Arc<Mutex<Focus>>;

fn lock(focus: &Shared) -> MutexGuard<'_, Focus> {
    focus.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts both threads. `connect` makes a connection to the session bus, and
/// `own` is the bar's app id.
pub fn start(own: &str, connect: impl Fn() -> zbus::Result<Connection>) -> zbus::Result<(Sender<Ask>, Receiver<News>)> {
    let focus: Shared = Arc::new(Mutex::new(Focus::new(own)));
    let (ask, asked) = async_channel::unbounded();
    let (tell, news) = async_channel::unbounded();
    let (ears, mouth) = (connect()?, connect()?);
    // Listening before returning, so nothing said from now on is missed.
    let heard = MessageIterator::from(&ears);
    monitor(&ears)?;
    std::thread::spawn({
        let (focus, tell) = (focus.clone(), tell.clone());
        move || listen(heard, &focus, &tell)
    });
    std::thread::spawn(move || answer(&Snake { bus: mouth, focus }, &asked, &tell));
    Ok((ask, news))
}

/// Turns `bus` into a monitor of what is said to and by snake.
fn monitor(bus: &Connection) -> zbus::Result<()> {
    let rules = [
        format!("type='method_call',destination='{SNAKE}',interface='{SNAKE}',member='FocusChanged'"),
        format!("type='method_return',sender='{SNAKE}'"),
    ];
    bus.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus.Monitoring"),
        "BecomeMonitor",
        &(rules.as_slice(), 0u32),
    )?;
    Ok(())
}

fn listen(heard: MessageIterator, focus: &Shared, tell: &Sender<News>) {
    for message in heard {
        let message = match message {
            Ok(m) => m,
            Err(e) => {
                log::line(format_args!("listening for focus failed: {e}"));
                return;
            }
        };
        let header = message.header();
        match message.message_type() {
            Type::MethodCall if header.member().is_some_and(|m| m == "FocusChanged") => {
                let (Some(sender), Ok(args)) = (header.sender(), message.body().deserialize::<Args>()) else { continue };
                lock(focus).called(sender.as_str(), message.primary_header().serial_num().get(), args);
            }
            Type::MethodReturn => {
                let (Some(to), Some(serial)) = (header.destination(), header.reply_serial()) else { continue };
                // Other methods answer other things.
                let Ok(json) = message.body().deserialize::<String>() else { continue };
                let shown = lock(focus).answered(to.as_str(), serial.get(), &json);
                if shown.is_some_and(|s| tell.send_blocking(News::Shown(s)).is_err()) {
                    return;
                }
            }
            _ => {}
        }
    }
}

struct Snake {
    bus: Connection,
    focus: Shared,
}

impl Snake {
    fn call(&self, method: &str, body: &(impl serde::Serialize + zbus::zvariant::DynamicType)) -> zbus::Result<String> {
        self.bus.call_method(Some(SNAKE), PATH, Some(SNAKE), method, body)?.body().deserialize()
    }

    /// Points snake back at the shown app if it was told of the bar. True if
    /// it had to: whatever it offered before is void then.
    fn refocus(&self) -> zbus::Result<bool> {
        let Some(args) = lock(&self.focus).repeat() else { return Ok(false) };
        self.call("FocusChanged", &args)?;
        Ok(true)
    }

    fn open(&self, id: &str) -> zbus::Result<Vec<Item>> {
        let mut json = String::new();
        for _ in 0..TRIES {
            self.refocus()?;
            json = self.call("OpenSubmenu", &(id,))?;
            if lock(&self.focus).repeat().is_none() {
                break;
            }
        }
        wire::parse(&json).map(|r| r.items).map_err(|e| zbus::Error::Failure(e.to_string()))
    }

    /// The keys that do it instead, or empty.
    fn activate(&self, menu: &str, id: &str, action: &str) -> zbus::Result<String> {
        if self.refocus()? {
            // snake runs only what it has offered since.
            self.call("OpenSubmenu", &(menu,))?;
        }
        self.call("ActivateItem", &(id, action))
    }
}

fn answer(snake: &Snake, asked: &Receiver<Ask>, tell: &Sender<News>) {
    while let Ok(ask) = asked.recv_blocking() {
        // Scrubbing over the titles: only the last one matters.
        match latest(ask, asked, |a| matches!(a, Ask::Open { .. })) {
            Ask::Open { ticket, id } => {
                let items = snake.open(&id).inspect_err(|e| log::line(format_args!("opening {id} failed: {e}"))).ok();
                if tell.send_blocking(News::Items { ticket, items }).is_err() {
                    return;
                }
            }
            Ask::PowerMode(mode) => run::start(&power::switch(&mode)),
            Ask::Activate { menu, id, action } => {
                let window = lock(&snake.focus).window();
                match snake.activate(&menu, &id, &action) {
                    Ok(keys) if keys.is_empty() => {}
                    Ok(keys) => {
                        if tell.send_blocking(News::Keys { window, keys }).is_err() {
                            return;
                        }
                    }
                    Err(e) => log::line(format_args!("running {id} failed: {e}")),
                }
            }
        }
    }
}
