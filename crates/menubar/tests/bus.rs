//! The bus threads against a stand-in snake on a bus of their own.
mod common;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_channel::{Receiver, Sender};
use common::{connect, Bus};
use efny_menubar::bus::{self, Ask, News};
use efny_menubar::focus::Args;
use efny_menubar::settings;
use zbus::blocking::{connection::Builder, Connection};

const SNAKE: &str = "com.escapefromny.snake";
const PATH: &str = "/com/escapefromny/snake";
const BAR: &str = "com.escapefromny.menubar";

#[derive(Default)]
struct Seen {
    window: u32,
    /// The window each menu was opened for since snake was last told of one.
    offered: Vec<String>,
    log: Vec<String>,
}

struct Snake(Arc<Mutex<Seen>>);

#[zbus::interface(name = "com.escapefromny.snake")]
impl Snake {
    #[allow(clippy::too_many_arguments)]
    fn focus_changed(&self, app: &str, _t: &str, window: u32, _p: u32, _b: &str, _m: &str, _a: &str, _x: &str, _w: &str) -> String {
        let mut seen = self.0.lock().unwrap();
        seen.window = window;
        seen.offered.clear();
        seen.log.push(format!("focus {window}"));
        format!(r#"{{"app_name":"{app}","items":[]}}"#)
    }

    fn open_submenu(&self, id: &str) -> String {
        let mut seen = self.0.lock().unwrap();
        seen.offered.push(id.into());
        let entry = format!("open {id} for {}", seen.window);
        seen.log.push(entry.clone());
        if id == "broken" { "oops".into() } else { format!(r#"{{"items":[{{"label":"{entry}"}}]}}"#) }
    }

    fn activate_item(&self, id: &str, action: &str) -> String {
        let mut seen = self.0.lock().unwrap();
        let entry = format!("run {id} {action} for {} offered {:?}", seen.window, seen.offered);
        seen.log.push(entry);
        String::new()
    }
}

struct World {
    seen: Arc<Mutex<Seen>>,
    extension: Connection,
    ask: Sender<Ask>,
    news: Receiver<News>,
    _snake: Connection,
    _bus: Bus,
}

fn world() -> World {
    let bus = Bus::new();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let snake = Builder::address(bus.1.as_str()).unwrap()
        .serve_at(PATH, Snake(seen.clone())).unwrap()
        .name(SNAKE).unwrap()
        .build().unwrap();
    let extension = bus.connect();
    let (ask, news) = bus::start(BAR, || connect(&bus.1)).unwrap();
    World { seen, extension, ask, news, _snake: snake, _bus: bus }
}

impl World {
    /// The extension says `app`'s `window` has the focus.
    fn focus(&self, app: &str, window: u32) {
        let s = String::new;
        let args: Args = (app.into(), "t".into(), window, 1, s(), s(), s(), s(), s());
        self.extension.call_method(Some(SNAKE), PATH, Some(SNAKE), "FocusChanged", &args).unwrap();
    }

    fn next(&self) -> News {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            if let Ok(n) = self.news.try_recv() {
                return n;
            }
            assert!(Instant::now() < end, "nothing was heard");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn shown(&self) -> (u32, String) {
        match self.next() {
            News::Shown(s) => (s.window, s.reply.app_name),
            other => panic!("{other:?}"),
        }
    }

    /// The label the menu came back with, past any repeat of the bar.
    fn open(&self, ticket: u64, id: &str) -> Option<String> {
        self.ask.send_blocking(Ask::Open { ticket, id: id.into() }).unwrap();
        loop {
            if let News::Items { ticket: t, items } = self.next() {
                assert_eq!(t, ticket);
                return items.map(|i| i[0].label.clone());
            }
        }
    }

    /// Waits until the last thing snake was asked starts with `what`.
    fn wait_for(&self, what: &str) -> String {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let last = self.seen.lock().unwrap().log.last().cloned().unwrap_or_default();
            if last.starts_with(what) {
                return last;
            }
            assert!(Instant::now() < end, "last was {last:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn shows_what_the_extension_focuses_and_nothing_else() {
    let w = world();
    w.focus("files", 10);
    assert_eq!(w.shown(), (10, "files".into()));
    w.focus(BAR, 99);
    w.focus("mail", 11);
    assert_eq!(w.shown(), (11, "mail".into()), "never the bar itself");
}

#[test]
fn opens_the_shown_apps_menus_even_with_the_bar_focused() {
    let w = world();
    w.focus("files", 10);
    w.shown();
    assert_eq!(w.open(1, "k:file").unwrap(), "open k:file for 10");
    assert_eq!(w.seen.lock().unwrap().log, ["focus 10", "open k:file for 10"], "nothing repeated without need");
    w.focus(BAR, 99);
    assert_eq!(w.open(2, "k:edit").unwrap(), "open k:edit for 10");
}

#[test]
fn an_item_is_offered_again_before_it_runs() {
    let w = world();
    w.focus("files", 10);
    w.shown();
    w.open(1, "k:file");
    let run = || w.ask.send_blocking(Ask::Activate { menu: "k:file".into(), id: "x:new".into(), action: "app.new".into() }).unwrap();
    run();
    assert_eq!(w.wait_for("run"), r#"run x:new app.new for 10 offered ["k:file"]"#);
    w.focus(BAR, 99);
    // Heard before it is asked: the listener is another thread.
    std::thread::sleep(Duration::from_millis(100));
    run();
    w.wait_for("run");
    assert_eq!(w.seen.lock().unwrap().log[3..], ["focus 99", "focus 10", "open k:file for 10", r#"run x:new app.new for 10 offered ["k:file"]"#]);
}

#[test]
fn the_bars_focus_alone_is_not_answered() {
    let w = world();
    w.focus("files", 10);
    w.shown();
    w.focus(BAR, 99);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(w.seen.lock().unwrap().log, ["focus 10", "focus 99"], "or it and the extension would go on for ever");
}

#[test]
fn a_menu_that_cannot_be_read_is_no_menu() {
    let w = world();
    w.focus("files", 10);
    w.shown();
    assert_eq!(w.open(1, "broken"), None);
    assert_eq!(w.open(2, "k:file").unwrap(), "open k:file for 10", "and the next one still opens");
}

#[test]
fn hears_that_the_desktops_settings_changed() {
    const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
    let bus = Bus::new();
    let (tell, heard) = async_channel::unbounded();
    settings::watch(bus.connect(), move || tell.send_blocking(()).is_ok()).unwrap();
    let portal = bus.connect();
    let say = |namespace: &str, member: &str| {
        let value = zbus::zvariant::Value::from("24h");
        portal.emit_signal(None::<&str>, PORTAL_PATH, "org.freedesktop.portal.Settings", member, &(namespace, "clock-format", value)).unwrap();
    };
    say("org.gnome.desktop.privacy", "SettingChanged");
    say("org.gnome.desktop.interface", "SomethingElse");
    say("org.gnome.desktop.interface", "SettingChanged");
    let end = Instant::now() + Duration::from_secs(5);
    while heard.is_empty() {
        assert!(Instant::now() < end, "nothing was heard");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(heard.len(), 1, "only the one that matters");
}
