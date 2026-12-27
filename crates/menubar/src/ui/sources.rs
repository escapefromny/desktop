//! Starts everything the bar hears from, and what does what it asks for.
use std::time::Duration;

use async_channel::{Receiver, Sender};
use zbus::blocking::{connection::Builder, Connection};

use super::{Mode, APP_ID};
use crate::bluetooth::{self, Bluetooth};
use crate::bus::{Ask, News};
use crate::host::{self, Said, Screen, ToShell};
use crate::net::Net;
use crate::power::{self, Power};
use crate::prefs::{self, Prefs};
use crate::settings::{self, Settings};
use crate::sound::{self, Sound};
use crate::tray::{self, TrayItem};
use crate::wifi;
use crate::{bus, demo, log};

/// Something on the computer changed.
pub enum Change {
    Settings(Settings),
    Prefs(Prefs),
    Power(Power),
    Tray(Vec<TrayItem>),
    /// None without anything to hear it from.
    Sound(Option<Sound>),
    Net(Net),
    /// None without the hardware.
    Bluetooth(Option<Bluetooth>),
    /// The shell.
    Host(Said),
    /// The app in front, or a menu that was asked for.
    News(News),
}

/// Whom to ask for what.
pub struct Doors {
    pub ask: Sender<Ask>,
    /// About tray menus.
    pub tray: Sender<Ask>,
    pub sound: Sender<sound::Wish>,
    pub wifi: Sender<wifi::Wish>,
    pub bluetooth: Sender<bluetooth::Wish>,
    /// The shell, if it runs the bar.
    pub host: Option<Sender<ToShell>>,
}

const PATIENCE: Duration = Duration::from_secs(5);
/// An app that does not answer is not waited for long, as others' icons and
/// menus wait with it.
const TRAY_PATIENCE: Duration = Duration::from_secs(2);
/// BlueZ answers when a device is connected, or was not to be found.
const DEVICE_PATIENCE: Duration = Duration::from_secs(60);

fn session(patience: Duration) -> zbus::Result<Connection> {
    Builder::session()?.method_timeout(patience).build()
}

fn system(patience: Duration) -> zbus::Result<Connection> {
    Builder::system()?.method_timeout(patience).build()
}

/// Tells of a `T` as the change that `kind` makes of it; false if nobody
/// listens any more.
fn teller<T>(tell: &Sender<Change>, kind: impl Fn(T) -> Change + Send + Sync + 'static) -> impl Fn(T) -> bool + Send + Sync + 'static {
    let tell = tell.clone();
    move |t| tell.send_blocking(kind(t)).is_ok()
}

/// Goes without what cannot be had.
fn or_without(what: &str, result: zbus::Result<()>) {
    if let Err(e) = result {
        log::line(format_args!("going without {what}: {e}"));
    }
}

/// Passes on what comes from `news`.
fn relay(news: Receiver<News>, tell: impl Fn(News) -> bool + Send + 'static) {
    std::thread::spawn(move || while news.recv_blocking().is_ok_and(&tell) {});
}

/// Meets the shell on stdin and stdout.
fn meet(tell: &Sender<Change>) -> Result<(Sender<ToShell>, Screen), String> {
    let (ask, said, screen) = host::start(std::io::stdin(), std::io::stdout())?;
    let tell = teller(tell, Change::Host);
    std::thread::spawn(move || while said.recv_blocking().is_ok_and(&tell) {});
    Ok((ask, screen))
}

fn watch_tray(tell: &Sender<Change>, asked: Receiver<Ask>) -> zbus::Result<()> {
    let connect = || session(TRAY_PATIENCE);
    let (tell_menus, menus) = async_channel::unbounded();
    tray::menu::answer(connect()?, asked, tell_menus);
    relay(menus, teller(tell, Change::News));
    tray::watch(connect()?, connect()?, tray::keep::file(), teller(tell, Change::Tray))
}

/// Everything started for the bar, including live watchers kept alive until exit.
pub struct Started {
    pub doors: Doors,
    pub changes: Receiver<Change>,
    pub screen: Option<Screen>,
    pub prefs_watch: Option<prefs::Watch>,
}

/// Starts it all, on the made-up computer in the demo. An error is having no
/// session bus, without which there are no menus, or no shell to be hosted by.
pub fn start(mode: Mode) -> Result<Started, String> {
    let (tell, changes) = async_channel::unbounded();
    // First, as it does not wait long for a hello.
    let (host, screen) = if mode == Mode::Hosted { meet(&tell).map(|(h, s)| (Some(h), Some(s)))? } else { (None, None) };
    let (tray, asked_tray) = async_channel::unbounded();
    let (sound, sound_wishes) = async_channel::unbounded();
    let (wifi, wifi_wishes) = async_channel::unbounded();
    let (bluetooth, bluetooth_wishes) = async_channel::unbounded();
    let (powered, heard) = (teller(&tell, Change::Power), teller(&tell, Change::Sound));
    let (reached, paired) = (teller(&tell, Change::Net), teller(&tell, Change::Bluetooth));
    let (ask, news) = if mode == Mode::Demo {
        let _ = tell.try_send(Change::Tray(demo::tray()));
        demo::sound(sound_wishes, heard);
        let net = demo::net(wifi_wishes, reached);
        demo::bluetooth(bluetooth_wishes, paired);
        demo::start(powered, net)
    } else {
        or_without("tray icons", watch_tray(&tell, asked_tray));
        or_without("batteries", system(PATIENCE).and_then(|bus| power::watch(bus, powered)));
        or_without("the network", wifi::nm::start(|| system(PATIENCE), wifi_wishes, reached));
        or_without("Bluetooth", bluetooth::bluez::start(|| system(DEVICE_PATIENCE), Default::default(), bluetooth_wishes, paired));
        if let Some(path) = pulseaudio::socket_path_from_env() {
            sound::pulse::watch(path.clone(), heard);
            sound::pulse::obey(path, sound_wishes);
        } else {
            log::line("going without sound: there is no server");
        }
        bus::start(APP_ID, || session(PATIENCE)).map_err(|e| e.to_string())?
    };
    relay(news, teller(&tell, Change::News));
    // Watched before the bar first reads them, so no change is missed.
    let changed = teller(&tell, |()| Change::Settings(Settings::read()));
    or_without("news of settings", session(PATIENCE).and_then(|bus| settings::watch(bus, move || changed(()))));
    let prefs_watch = prefs::watch(teller(&tell, Change::Prefs));
    Ok(Started { doors: Doors { ask, tray, sound, wifi, bluetooth, host }, changes, screen, prefs_watch })
}
