//! Bluetooth to play with. The keyboard is out of reach.
use std::time::Duration;

use async_channel::Receiver;

use crate::bluetooth::{Bluetooth, Device, Wish};
use crate::log;
use crate::wifi::Link;

const SLOW: Duration = Duration::from_millis(1200);
const AWAY: &str = "Snake\u{2019}s Keyboard";

pub fn bluetooth(wishes: Receiver<Wish>, tell: impl Fn(Option<Bluetooth>) -> bool + Send + 'static) {
    let device = |name: &str, battery, link| Device { path: name.into(), name: name.into(), battery, link, trouble: None };
    let devices = vec![device("Headphones", Some(45), Link::Up), device("MX Master 3S", Some(80), Link::None), device(AWAY, None, Link::None)];
    let mut bluetooth = Bluetooth { on: true, blocked: false, devices };
    std::thread::spawn(move || {
        while tell(Some(bluetooth.clone())) {
            let Ok(wish) = wishes.recv_blocking() else { return };
            log::line(format_args!("wished {wish:?}"));
            bluetooth.foresee(&wish);
            let Wish::Connect(path) = wish else { continue };
            tell(Some(bluetooth.clone()));
            std::thread::sleep(SLOW);
            if let Some(d) = bluetooth.devices.iter_mut().find(|d| d.path == path) {
                (d.link, d.trouble) = if path == AWAY { (Link::None, Some("Couldn\u{2019}t Connect".into())) } else { (Link::Up, None) };
            }
        }
    });
}
