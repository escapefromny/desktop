//! A network to play with: Wi-Fi, and a cable from the demo's own menu. The password of every network is "password".
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_channel::Receiver;

use crate::log;
use crate::net::{Net, Wired};
use crate::wifi::{Link, Lock, Network, Wifi, Wish};

const SLOW: Duration = Duration::from_millis(1200);

const UP: Option<Wired> = Some(Wired::Up { internet: true });
/// What there is to connect with: a name, the cable's port, and whether
/// there is a Wi-Fi card.
pub const CASES: [(&str, Option<Wired>, bool); 6] = [
    ("Wi-Fi Alone", Some(Wired::Unplugged), true),
    ("Cable and Wi-Fi", UP, true),
    ("Cable without Internet", Some(Wired::Up { internet: false }), true),
    ("Cable, Connecting", Some(Wired::Connecting), true),
    ("Cable and No Wi-Fi Card", UP, false),
    ("No Cable and No Wi-Fi Card", Some(Wired::Unplugged), false),
];

struct Inner<T> {
    now: Mutex<(usize, Wifi)>,
    tell: T,
}

impl<T: Fn(Net) -> bool> Inner<T> {
    /// Changes something and tells of it.
    fn change(&self, how: impl FnOnce(&mut (usize, Wifi))) -> bool {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        how(&mut now);
        let (_, wired, card) = CASES[now.0];
        let by_cable = matches!(wired, Some(Wired::Up { .. }));
        (self.tell)(Net { wifi: card.then(|| now.1.clone()), wired, by_cable })
    }
}

/// Returns what changes to one of `CASES`.
pub fn net(wishes: Receiver<Wish>, tell: impl Fn(Net) -> bool + Send + Sync + 'static) -> impl Fn(usize) + Send + 'static {
    let network = |name: &str, strength, lock| Network { ssid: name.into(), strength, lock, known: false, link: Link::None, trouble: None };
    let psk = Lock::Password { sae: false };
    let networks = vec![
        Network { known: true, link: Link::Up, ..network("Escape From NY", 90, psk) },
        Network { known: true, ..network("Liberty Island", 55, psk) },
        network("Chock Full O\u{2019} Nuts", 70, psk),
        network("Free Wi-Fi", 45, Lock::Open),
        network("Police Force", 80, Lock::Other),
        network("The Duke", 25, Lock::Password { sae: true }),
    ];
    let wifi = Wifi { on: true, blocked: false, networks };
    let inner = Arc::new(Inner { now: Mutex::new((0, wifi)), tell });
    let theirs = inner.clone();
    std::thread::spawn(move || {
        while inner.change(|_| ()) {
            let Ok(wish) = wishes.recv_blocking() else { return };
            log::line(format_args!("wished {wish:?}"));
            inner.change(|(_, wifi)| wifi.foresee(&wish));
            let Wish::Join { ssid, password } = wish else { continue };
            std::thread::sleep(SLOW);
            inner.change(|(_, wifi)| {
                let Some(n) = wifi.networks.iter_mut().find(|n| n.ssid == ssid) else { return };
                if password.is_none_or(|p| p.0 == "password") {
                    (n.link, n.known) = (Link::Up, true);
                } else {
                    (n.link, n.trouble) = (Link::None, Some("Wrong Password".into()));
                }
            });
        }
    });
    move |case| {
        theirs.change(|now| now.0 = case);
    }
}
