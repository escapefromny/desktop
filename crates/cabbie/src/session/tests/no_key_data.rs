//! No key data crosses the interface (keys.md, D-Bus): typing changes
//! nothing `Status()` reports and sends no signal, and no member or
//! argument of the live object carries a key code.

use super::*;

#[test]
fn typing_changes_no_status_and_sends_no_signal() {
    let mut rig = Rig::start(Options {
        files: vec![keymap("one", "{}", "\"Cmd-K\" = \"F9\"")],
        devices: kbd(),
        ..Options::default()
    });
    let before = rig.dict();
    let dev = rig.id("event4");
    let n = rig.count(|rig| {
        for name in ["Q", "Z", "LEFTMETA", "K", "F15"] {
            rig.key(dev, code(name), 1);
            rig.key(dev, code(name), 2);
            rig.key(dev, code(name), 0);
        }
    });
    assert_eq!(n, 0);
    assert_eq!(rig.dict(), before);
    assert!(!rig.seen.take_keys().is_empty(), "the keys did go out");
}

#[test]
fn the_live_object_has_no_integer_argument_or_property() {
    let rig = Rig::start(Options::default());
    let reply = rig
        .client
        .call_method(
            Some(cabbie_dbus::BUS_NAME),
            cabbie_dbus::OBJECT_PATH,
            Some("org.freedesktop.DBus.Introspectable"),
            "Introspect",
            &(),
        )
        .unwrap();
    let xml: String = reply.body().deserialize().unwrap();
    let ours = xml
        .split("<interface name=\"com.escapefromny.cabbie1\">")
        .nth(1)
        .unwrap();
    let ours = &ours[..ours.find("</interface>").unwrap()];
    // DisplayChords (`s s as -> as`) is a member like the rest here: its
    // answers are mappings from the configuration, not key events, and it
    // carries no integer, so the check stays whole.
    for t in [
        "\"y\"", "\"n\"", "\"q\"", "\"i\"", "\"u\"", "\"x\"", "\"t\"", "\"h\"",
    ] {
        assert!(!ours.contains(&format!("type={t}")), "{t} in {ours}");
    }
    for m in [
        "SetFocus",
        "SetScreenFocus",
        "SetEnabled",
        "SetFeature",
        "SetSetting",
        "Status",
        "StatusChanged",
        "DisplayChords",
    ] {
        assert!(ours.contains(&format!("name=\"{m}\"")), "{m} missing");
    }
}
