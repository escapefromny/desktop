//! snake's `DisplayNames` property (B1-17): the `names.json` overrides,
//! the user's over the shipped ones, keyed by the lowercased app id, read
//! again on every FocusChanged and announced with PropertiesChanged when
//! they change.

mod bus_support;
mod fake_app;

use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use bus_support::*;
use fake_app::client::*;
use zbus::blocking::fdo::PropertiesProxy;
use zbus::blocking::MessageIterator;
use zbus::names::InterfaceName;
use zbus::zvariant::OwnedValue;
use zbus::MatchRule;

const PATH: &str = "/com/escapefromny/snake";
const IFACE: &str = "com.escapefromny.snake";

type Names = HashMap<String, String>;

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn names(entries: &[(&str, &str)]) -> Names {
    entries
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn properties(c: &Client) -> PropertiesProxy<'static> {
    PropertiesProxy::builder(&c.conn)
        .destination(SNAKE)
        .unwrap()
        .path(PATH)
        .unwrap()
        .build()
        .unwrap()
}

/// The property as a client reads it now.
fn read(c: &Client) -> Names {
    let iface = InterfaceName::try_from(IFACE).unwrap();
    let value: OwnedValue = properties(c).get(iface, "DisplayNames").unwrap();
    Names::try_from(value).unwrap()
}

/// A receiver for every PropertiesChanged snake emits on its object: the
/// interface, the changed `DisplayNames` (if it is there) and the
/// invalidated names.
type Change = (String, Option<Names>, Vec<String>);

fn changes(c: &Client) -> mpsc::Receiver<Change> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface("org.freedesktop.DBus.Properties")
        .unwrap()
        .member("PropertiesChanged")
        .unwrap()
        .path(PATH)
        .unwrap()
        .build();
    let iter = MessageIterator::for_match_rule(rule, &c.conn, None).unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for msg in iter {
            let Ok(msg) = msg else { return };
            let (iface, changed, invalidated): (String, HashMap<String, OwnedValue>, Vec<String>) =
                msg.body().deserialize().unwrap();
            let shown = changed
                .get("DisplayNames")
                .map(|v| Names::try_from(v.try_clone().unwrap()).unwrap());
            if tx.send((iface, shown, invalidated)).is_err() {
                return;
            }
        }
    });
    rx
}

fn focus(c: &Client, app_id: &str) -> String {
    let reply = c.focus(&Window {
        app_id,
        ..Window::default()
    });
    reply["app_name"].as_str().unwrap().to_string()
}

/// The next change, within a second of the FocusChanged reply that sent it
/// (snake emits before it replies).
fn next(rx: &mpsc::Receiver<Change>) -> Change {
    rx.recv_timeout(Duration::from_secs(5))
        .expect("no PropertiesChanged")
}

fn none_within(rx: &mpsc::Receiver<Change>, what: &str) {
    if let Ok(change) = rx.recv_timeout(Duration::from_millis(300)) {
        panic!("unexpected PropertiesChanged ({what}): {change:?}");
    }
}

#[test]
fn display_names_follow_names_json_and_agree_with_the_focus_reply() {
    let bus = Bus::new("dispnames");
    let share = bus.home().join("share");
    write(
        &share.join("applications/google-chrome.desktop"),
        "[Desktop Entry]\nType=Application\nName=Google Chrome\n",
    );
    write(
        &share.join("applications/org.example.App.desktop"),
        "[Desktop Entry]\nType=Application\nName=Desktop App\n",
    );
    let shipped = bus.home().join("shipped");
    let user = bus.home().join(".config/escapefromny/menus/names.json");
    write(
        &shipped.join("names.json"),
        r#"{"google-chrome": "Chrome", "org.example.App": "Shipped App"}"#,
    );
    write(&user, r#"{"ORG.EXAMPLE.APP": "My App"}"#);

    let _snake = bus.snake_with(&[
        ("XDG_DATA_DIRS", share.to_str().unwrap()),
        ("SNAKE_SHIPPED_MENUS_DIR", shipped.to_str().unwrap()),
        ("LANG", "C"),
    ]);
    bus.wait_owned(SNAKE);
    let c = Client {
        conn: bus.connect(),
    };

    // Read at startup: the user's entry over the shipped one, keys lowercased.
    assert_eq!(
        read(&c),
        names(&[("google-chrome", "Chrome"), ("org.example.app", "My App")])
    );
    // The name snake sends is the property's entry, not the desktop Name.
    assert_eq!(focus(&c, "Google-chrome"), "Chrome");
    assert_eq!(focus(&c, "org.example.App"), "My App");

    let rx = changes(&c);
    // Nothing changed: a focus sends no PropertiesChanged.
    focus(&c, "google-chrome");
    none_within(&rx, "unchanged names.json");

    // The user renames Chrome: the next focus announces the new map, with
    // its value, and the property reads it.
    write(
        &user,
        r#"{"ORG.EXAMPLE.APP": "My App", "google-chrome": "Browser"}"#,
    );
    assert_eq!(focus(&c, "org.example.Other"), "Other");
    let want = names(&[("google-chrome", "Browser"), ("org.example.app", "My App")]);
    assert_eq!(next(&rx), (IFACE.to_string(), Some(want.clone()), vec![]));
    assert_eq!(read(&c), want);
    assert_eq!(focus(&c, "google-chrome"), "Browser");
    none_within(&rx, "announced once");

    // A malformed user file names nothing: the shipped entries come back.
    write(&user, "{ not json");
    focus(&c, "org.example.App");
    let want = names(&[
        ("google-chrome", "Chrome"),
        ("org.example.app", "Shipped App"),
    ]);
    assert_eq!(next(&rx).1, Some(want.clone()));
    assert_eq!(read(&c), want);
    assert_eq!(focus(&c, "org.example.App"), "Shipped App");

    // Both files gone: no overrides, and the desktop Name is snake's name.
    std::fs::remove_file(&user).unwrap();
    std::fs::remove_file(shipped.join("names.json")).unwrap();
    assert_eq!(focus(&c, "google-chrome"), "Google Chrome");
    assert_eq!(next(&rx).1, Some(names(&[])));
    assert_eq!(read(&c), names(&[]));
}

#[test]
fn display_names_is_empty_without_names_files() {
    let bus = Bus::new("dispnames-none");
    let shipped = bus.home().join("shipped");
    std::fs::create_dir_all(&shipped).unwrap();
    let _snake = bus.snake_with(&[("SNAKE_SHIPPED_MENUS_DIR", shipped.to_str().unwrap())]);
    bus.wait_owned(SNAKE);
    let c = Client {
        conn: bus.connect(),
    };
    assert_eq!(read(&c), names(&[]));
    // GetAll lists it with the interface's other properties (there are none).
    let iface = InterfaceName::try_from(IFACE).unwrap();
    let all = properties(&c).get_all(iface).unwrap();
    assert_eq!(all.keys().collect::<Vec<_>>(), ["DisplayNames"]);
}
