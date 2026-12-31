//! The tray threads against stand-in apps on a bus of their own.
mod common;

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_channel::{Receiver, Sender};
use common::{next, Bus};
use efny_menubar::bus::{Ask, News};
use efny_menubar::rows::Source;
use efny_menubar::tray::picture::SIDE;
use efny_menubar::tray::{self, menu, TrayItem};
use efny_menubar::wire::Kind;
use zbus::blocking::{connection::Builder, Connection};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";

#[derive(Clone)]
struct Look {
    status: &'static str,
    label: &'static str,
    pixels: Vec<(i32, i32, Vec<u8>)>,
    menu: &'static str,
}

fn look() -> Look {
    Look { status: "Active", label: "", pixels: vec![(2, 2, vec![255; 16])], menu: "/Menu" }
}

struct Icon(Arc<Mutex<Look>>, Sender<String>);

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Icon {
    #[zbus(property)]
    fn status(&self) -> String {
        self.0.lock().unwrap().status.into()
    }
    #[zbus(property)]
    fn title(&self) -> String {
        "App".into()
    }
    #[zbus(property, name = "XAyatanaLabel")]
    fn label(&self) -> String {
        self.0.lock().unwrap().label.into()
    }
    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<(i32, i32, Vec<u8>)> {
        self.0.lock().unwrap().pixels.clone()
    }
    #[zbus(property)]
    fn menu(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(self.0.lock().unwrap().menu).unwrap()
    }
    fn activate(&self, _x: i32, _y: i32) {
        self.1.send_blocking("activated".into()).unwrap();
    }
}

type Props = HashMap<String, OwnedValue>;
type Node = (i32, Props, Vec<OwnedValue>);

fn node(id: i32, props: &[(&str, Value<'static>)], children: Vec<Node>) -> Node {
    let props = props.iter().map(|(k, v)| (k.to_string(), v.try_clone().unwrap().try_into().unwrap())).collect();
    (id, props, children.into_iter().map(|c| Value::from(c).try_into().unwrap()).collect())
}

struct Menu(Sender<String>);

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn about_to_show(&self, id: i32) -> bool {
        self.0.send_blocking(format!("about {id}")).unwrap();
        true
    }
    fn event(&self, id: i32, what: &str, _data: Value<'_>, _time: u32) {
        self.0.send_blocking(format!("{what} {id}")).unwrap();
    }
    fn get_layout(&self, parent: i32, _depth: i32, _names: Vec<String>) -> (u32, Node) {
        let label = |l: &'static str| ("label", Value::from(l));
        let children = if parent == 4 {
            vec![node(41, &[label("Late")], vec![])]
        } else {
            vec![
                node(1, &[label("_Open"), ("shortcut", Value::from(vec![vec!["Control", "o"]]))], vec![]),
                node(2, &[("type", Value::from("separator"))], vec![]),
                node(3, &[label("On"), ("toggle-type", Value::from("checkmark")), ("toggle-state", Value::from(1i32))], vec![]),
                node(4, &[label("Lazy"), ("children-display", Value::from("submenu"))], vec![]),
                node(5, &[label("Full"), ("children-display", Value::from("submenu"))], vec![node(51, &[label("In")], vec![])]),
                node(6, &[label("Hidden"), ("visible", Value::from(false))], vec![]),
                node(7, &[label("Dim"), ("enabled", Value::from(false))], vec![]),
            ]
        };
        (1, node(parent, &[], children))
    }
}

struct App {
    bus: Connection,
    look: Arc<Mutex<Look>>,
    heard: Receiver<String>,
}

fn app(bus: &Bus, look: Look) -> App {
    let (tell, heard) = async_channel::unbounded();
    let look = Arc::new(Mutex::new(look));
    let conn = Builder::address(bus.1.as_str()).unwrap()
        .serve_at("/Icon", Icon(look.clone(), tell.clone())).unwrap()
        .serve_at("/Menu", Menu(tell)).unwrap()
        .build().unwrap();
    App { bus: conn, look, heard }
}

impl App {
    fn register(&self) {
        self.bus.call_method(Some(WATCHER), WATCHER_PATH, Some(WATCHER), "RegisterStatusNotifierItem", &"/Icon").unwrap();
    }

    fn change(&self, change: impl FnOnce(&mut Look), signal: &str) {
        change(&mut self.look.lock().unwrap());
        self.bus.emit_signal(None::<&str>, "/Icon", ITEM, signal, &()).unwrap();
    }

    fn close(self) {
        self.bus.close().unwrap();
    }
}

fn watched(bus: &Bus) -> Receiver<Vec<TrayItem>> {
    // No file, and nowhere to put one.
    keeping(bus, "/dev/null/tray.toml".into())
}

/// With `file` saying whose icons keep their colours.
fn keeping(bus: &Bus, file: std::path::PathBuf) -> Receiver<Vec<TrayItem>> {
    let (tell, heard) = async_channel::unbounded();
    tray::watch(bus.connect(), bus.connect(), file, move |t| tell.send_blocking(t).is_ok()).unwrap();
    heard
}

#[test]
fn keeps_the_registry_when_nobody_does() {
    let bus = Bus::new();
    let heard = watched(&bus);
    let one = app(&bus, look());
    one.register();
    let items = next(&heard);
    assert_eq!((items.len(), items[0].title.as_str(), items[0].icon.is_some()), (1, "App", true));
    let Source::Ask(id) = &items[0].source else { panic!() };
    assert!(id.starts_with(menu::PREFIX));

    let two = app(&bus, Look { label: "Media", ..look() });
    two.register();
    two.register();
    assert_eq!(next(&heard).iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), ["", "Media"], "in the order they came, once each");

    two.change(|l| l.label = "F1", "XAyatanaNewLabel");
    assert_eq!(next(&heard)[1].label, "F1");
    two.change(|l| l.status = "Passive", "NewStatus");
    assert_eq!(next(&heard).len(), 1, "a passive one is not shown");
    two.change(|l| l.status = "Active", "NewStatus");
    assert_eq!(next(&heard).len(), 2);
    one.change(|l| l.pixels = vec![(2, 2, [[255, 9, 9, 9], [0; 4]].concat().repeat(2))], "NewIcon");
    let _ = next(&heard);
    one.change(|_| (), "NewToolTip");
    // Another colour, which is not shown.
    one.change(|l| l.pixels = vec![(2, 2, [[255, 200, 0, 0], [0; 4]].concat().repeat(2))], "NewIcon");
    std::thread::sleep(Duration::from_millis(100));
    assert!(heard.is_empty(), "nothing anyone can see changed");

    one.close();
    let left = next(&heard);
    assert_eq!((left.len(), left[0].label.as_str()), (1, "F1"), "an app that is gone takes its icon along");
}

/// Someone else's registry, spelled as GNOME's extension does.
struct Theirs(Arc<Mutex<Vec<String>>>);

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Theirs {
    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

#[test]
fn reads_someone_elses_registry_and_leaves_it_to_them() {
    let bus = Bus::new();
    let one = app(&bus, look());
    let entry = format!("{}@/Icon", one.bus.unique_name().unwrap());
    let theirs = |list: Vec<String>| {
        Builder::address(bus.1.as_str()).unwrap()
            .serve_at(WATCHER_PATH, Theirs(Arc::new(Mutex::new(list)))).unwrap()
            .name(WATCHER).unwrap()
            .build().unwrap()
    };
    let extension = theirs(vec![entry.clone(), ":1.999@/Gone".into()]);
    let heard = watched(&bus);
    assert_eq!(next(&heard).len(), 1, "one that cannot be read is left out");

    // Locking the screen turns the extension off, and unlocking on again.
    extension.close().unwrap();
    assert!(next(&heard).is_empty());
    let _back = theirs(vec![entry]);
    assert_eq!(next(&heard).len(), 1);
}

/// Two extensions keep a registry, and one of them lists only the path of an
/// app that gave no more.
#[test]
fn finds_whose_icon_it_is_when_only_its_path_is_listed() {
    let bus = Bus::new();
    let one = app(&bus, look());
    let two = app(&bus, Look { label: "Two", ..look() });
    // Never answers anyone, as most of what is on a real bus.
    let _silent = bus.connect();
    let list = Arc::new(Mutex::new(vec!["/Icon".to_string(), "/Icon".into(), "/Nobody".into()]));
    let theirs = Builder::address(bus.1.as_str()).unwrap()
        .serve_at(WATCHER_PATH, Theirs(list.clone())).unwrap()
        .name(WATCHER).unwrap()
        .build().unwrap();
    let started = std::time::Instant::now();
    let (tell, heard) = async_channel::unbounded();
    let quick = || Builder::address(bus.1.as_str()).unwrap().method_timeout(Duration::from_millis(500)).build().unwrap();
    tray::watch(quick(), quick(), "/dev/null/tray.toml".into(), move |t| tell.send_blocking(t).is_ok()).unwrap();
    let mut labels: Vec<_> = next(&heard).into_iter().map(|i| i.label).collect();
    labels.sort();
    assert_eq!(labels, ["", "Two"], "each once");
    assert!(started.elapsed() < Duration::from_millis(1500), "the silent are waited for together");

    // They are followed like any other.
    two.change(|l| l.label = "Zwei", "XAyatanaNewLabel");
    assert!(next(&heard).iter().any(|i| i.label == "Zwei"));
    one.close();
    list.lock().unwrap().remove(0);
    theirs.emit_signal(None::<&str>, WATCHER_PATH, WATCHER, "StatusNotifierItemUnregistered", &"/Icon").unwrap();
    let left = next(&heard);
    assert_eq!((left.len(), left[0].label.as_str()), (1, "Zwei"));
}

#[test]
fn an_app_too_busy_to_be_found_at_first_is_looked_for_again() {
    let bus = Bus::new();
    let _theirs = Builder::address(bus.1.as_str()).unwrap()
        .serve_at(WATCHER_PATH, Theirs(Arc::new(Mutex::new(vec!["/Icon".into()])))).unwrap()
        .name(WATCHER).unwrap()
        .build().unwrap();
    let heard = watched(&bus);
    std::thread::sleep(Duration::from_millis(300));
    assert!(heard.is_empty());
    let _late = app(&bus, look());
    let end = std::time::Instant::now() + Duration::from_secs(12);
    while heard.is_empty() && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(next(&heard).len(), 1);
}

fn menus(bus: &Bus) -> (Sender<Ask>, Receiver<News>) {
    let (ask, asked) = async_channel::unbounded();
    let (tell, news) = async_channel::unbounded();
    menu::answer(bus.connect(), asked, tell);
    (ask, news)
}

#[test]
fn opens_a_menu_and_chooses_from_it() {
    let bus = Bus::new();
    let one = app(&bus, look());
    let (ask, news) = menus(&bus);
    let id = menu::root(one.bus.unique_name().unwrap(), "/Menu");
    let open = |ticket, id: &str| {
        ask.send_blocking(Ask::Open { ticket, id: id.into() }).unwrap();
        match next(&news) {
            News::Items { ticket: t, items } if t == ticket => items,
            other => panic!("{other:?}"),
        }
    };
    let items = open(1, &id).unwrap();
    assert_eq!((next(&one.heard), next(&one.heard)), ("about 0".into(), "opened 0".into()), "told first, so that it can fill it in");
    assert_eq!(items.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), ["Open", "", "On", "Lazy", "Full", "Dim"]);
    assert_eq!((items[0].accel.as_str(), items[1].kind, items[2].toggle_state, items[5].enabled), ("Ctrl+O", Kind::Separator, true, false));
    assert_eq!((items[3].kind, items[3].children.len(), items[4].children[0].label.as_str()), (Kind::Submenu, 0, "In"));

    assert_eq!(open(2, &items[3].submenu_id).unwrap()[0].label, "Late");
    assert_eq!((next(&one.heard), next(&one.heard)), ("about 4".into(), "opened 4".into()));

    ask.send_blocking(Ask::Activate { menu: id.clone(), id: items[2].id.clone(), action: items[2].action.clone() }).unwrap();
    assert_eq!(next(&one.heard), "clicked 3");
    assert_eq!(open(3, &menu::root(":1.999", "/Menu")), None);
    assert_eq!(open(4, "nonsense"), None);
}

#[test]
fn an_icon_without_a_menu_can_still_be_opened() {
    let bus = Bus::new();
    let heard = watched(&bus);
    let one = app(&bus, Look { menu: "/NO_DBUSMENU", ..look() });
    one.register();
    let items = next(&heard);
    let Source::Rows(rows) = &items[0].source else { panic!() };
    let efny_menubar::rows::Row::Item { label, act: Some(efny_menubar::rows::Act::Daemon { menu, id, action }), .. } = &rows[0] else { panic!() };
    assert_eq!(label, "Open App");
    let (ask, _news) = menus(&bus);
    ask.send_blocking(Ask::Activate { menu: menu.clone(), id: id.clone(), action: action.clone() }).unwrap();
    assert_eq!(next(&one.heard), "activated");
}

#[test]
fn an_app_on_the_list_keeps_its_colours_and_the_list_may_change() {
    let (bus, dir) = (Bus::new(), tempfile::tempdir().unwrap());
    // The folder is made for whoever wants to put a file there.
    let file = dir.path().join("menubar/tray.toml");
    let heard = keeping(&bus, file.clone());
    let red = app(&bus, Look { pixels: vec![(2, 2, [255, 200, 0, 0].repeat(4))], ..look() });
    red.register();
    let colour = |items: Vec<TrayItem>| {
        let i = ((SIDE / 2 * SIDE + SIDE / 2) * 4) as usize;
        <[u8; 4]>::try_from(&items[0].icon.as_ref().unwrap().0[i..i + 4]).unwrap()
    };
    let (white, red) = ([255; 4], [0, 0, 200, 255]);
    assert_eq!(colour(next(&heard)), white);
    std::fs::write(&file, r#"keep_color = ["app"]"#).unwrap();
    assert_eq!(colour(next(&heard)), red);
    // A mistake changes nothing.
    std::fs::write(&file, "keep_color = [").unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert!(heard.is_empty());
    // Nor does a file that is still being written, empty at first.
    let mut slow = std::fs::File::create(&file).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    slow.write_all(b"# Whose icons keep their colours\n").unwrap();
    std::thread::sleep(Duration::from_millis(200));
    slow.write_all(b"keep_color = [\"app\"]\n").unwrap();
    drop(slow);
    std::thread::sleep(Duration::from_millis(200));
    assert!(heard.is_empty());
    std::fs::remove_file(&file).unwrap();
    assert_eq!(colour(next(&heard)), white);
    // Put in place whole, as editors do.
    let new = dir.path().join("new");
    std::fs::write(&new, r#"keep_color = ["App"]"#).unwrap();
    std::fs::rename(&new, &file).unwrap();
    assert_eq!(colour(next(&heard)), red);
}

#[test]
fn an_app_on_the_hide_list_is_hidden_live_and_returns_when_removed() {
    let (bus, dir) = (Bus::new(), tempfile::tempdir().unwrap());
    let file = dir.path().join("menubar/tray.toml");
    let heard = keeping(&bus, file.clone());
    let one = app(&bus, look());
    one.register();
    assert_eq!(next(&heard).len(), 1);

    // Hiding by case-insensitive title removes it from the bar immediately.
    std::fs::write(&file, r#"hide = ["app"]"#).unwrap();
    assert!(next(&heard).is_empty());

    // Malformed tray.toml changes nothing.
    std::fs::write(&file, "hide = [").unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert!(heard.is_empty());

    // Clearing the hide list brings the icon right back.
    std::fs::write(&file, "hide = []\n").unwrap();
    let back = next(&heard);
    assert_eq!((back.len(), back[0].title.as_str()), (1, "App"));
}
