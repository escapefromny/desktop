//! The interface is exactly dbus-contract.md's, and no key data crosses it:
//! checked on the introspection XML the running service publishes and on
//! the keys and types of `Status()`.

mod common;

use std::collections::BTreeMap;

use cabbie_config::{Context, Feature, KbType, Setting};
use cabbie_dbus::{BUS_NAME, DeviceClass, DeviceStatus, INTERFACE, OBJECT_PATH, Status};
use common::service::Harness;
use zbus::zvariant::Value;

fn introspect(h: &Harness) -> String {
    h.client
        .call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some("org.freedesktop.DBus.Introspectable"),
            "Introspect",
            &(),
        )
        .unwrap()
        .body()
        .deserialize::<String>()
        .unwrap()
}

/// A method or signal: its kind and its `(direction, type)` arguments.
type Member = (String, Vec<(String, String)>);

/// The `<interface name="com.escapefromny.cabbie1">` element's methods and
/// signals, by name.
fn members(xml: &str) -> BTreeMap<String, Member> {
    let start = xml
        .find(&format!("<interface name=\"{INTERFACE}\">"))
        .expect("interface is published");
    let body = &xml[start..start + xml[start..].find("</interface>").unwrap()];
    let mut out = BTreeMap::new();
    let mut current: Option<String> = None;
    for chunk in body.split('<').skip(1) {
        let attr = |name: &str| {
            let key = format!(" {name}=\"");
            chunk
                .find(&key)
                .map(|i| &chunk[i + key.len()..])
                .map(|r| r[..r.find('"').unwrap()].to_owned())
        };
        if chunk.starts_with("method ") || chunk.starts_with("signal ") {
            let name = attr("name").unwrap();
            out.insert(name.clone(), (chunk[..6].to_owned(), Vec::new()));
            current = Some(name);
        } else if chunk.starts_with("arg ") {
            let name = current.as_ref().expect("arg inside a member");
            let dir = attr("direction").unwrap_or_else(|| "in".into());
            out.get_mut(name)
                .unwrap()
                .1
                .push((dir, attr("type").unwrap()));
        } else if chunk.starts_with("property ") {
            panic!("the interface has no properties: {chunk}");
        }
    }
    out
}

fn member(kind: &str, args: &[(&str, &str)]) -> Member {
    let args = args.iter().map(|&(d, t)| (d.to_owned(), t.to_owned()));
    (kind.to_owned(), args.collect())
}

/// `DisplayChords(app_id s, wm_class s, accels as) -> as` (C1-a).
fn display_chords() -> Member {
    member(
        "method",
        &[("in", "s"), ("in", "s"), ("in", "as"), ("out", "as")],
    )
}

#[test]
fn the_interface_is_exactly_the_contract() {
    let h = Harness::start("shape");
    let found = members(&introspect(&h));
    let expected: BTreeMap<String, Member> = [
        (
            "SetFocus",
            member("method", &[("in", "s"), ("in", "s"), ("in", "s")]),
        ),
        ("SetScreenFocus", member("method", &[("in", "b")])),
        ("SetEnabled", member("method", &[("in", "b")])),
        ("SetFeature", member("method", &[("in", "s"), ("in", "b")])),
        ("SetSetting", member("method", &[("in", "s"), ("in", "v")])),
        ("Status", member("method", &[("out", "a{sv}")])),
        ("StatusChanged", member("signal", &[])),
        ("DisplayChords", display_chords()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    assert_eq!(found, expected);
}

#[test]
fn no_member_carries_key_data() {
    let h = Harness::start("no-keys");
    let xml = introspect(&h);
    let members = members(&xml);
    assert!(!members.is_empty());
    for (name, (kind, args)) in members {
        // keys.md: "No key events cross this interface". DisplayChords is
        // the one member allowed past these checks, by its exact name and
        // exact signature: it answers from the configuration which chord
        // makes each accelerator the caller names, so its strings are
        // mappings, not keys anyone pressed, and it has no integer either.
        // Every other member is held to the checks below as before.
        if name == "DisplayChords" {
            assert_eq!((kind, args), display_chords(), "{name}");
            continue;
        }
        let lower = name.to_lowercase();
        for word in ["key", "combo", "code", "chord", "press", "event"] {
            assert!(!lower.contains(word), "{name} looks like key data");
        }
        // Key codes and states are integers: every argument is a string, a
        // boolean, a variant (SetSetting's s-or-b) or Status's a{sv}, whose
        // values are checked below.
        for (_, ty) in args {
            assert!(
                ["s", "b", "v", "a{sv}"].contains(&ty.as_str()),
                "{name}: {ty}"
            );
        }
    }
}

const CONTRACT_KEYS: [&str; 16] = [
    "active_keymaps",
    "config_error",
    "context",
    "desktop",
    "desktop_version",
    "devices",
    "distro",
    "enabled",
    "features",
    "focus",
    "groups",
    "keymap_generation",
    "screen_focus",
    "setting_choices",
    "settings",
    "version",
];

/// Every signature reachable from `value`, through variants.
fn signatures(value: &Value<'_>, out: &mut Vec<String>) {
    out.push(value.value_signature().to_string());
    match value {
        Value::Value(v) => signatures(v, out),
        Value::Array(a) => a.iter().for_each(|v| signatures(v, out)),
        Value::Dict(d) => d.iter().for_each(|(k, v)| {
            signatures(k, out);
            signatures(v, out);
        }),
        Value::Structure(s) => s.fields().iter().for_each(|v| signatures(v, out)),
        _ => {}
    }
}

#[test]
fn status_has_exactly_the_contract_keys_and_no_key_data() {
    let h = Harness::start("status-keys");
    h.control.edit(|s| {
        s.devices.push(DeviceStatus {
            name: "cabbie-test kbd".into(),
            class: DeviceClass::Keyboard,
            kbtype: Some(KbType::Windows),
            grabbed: true,
            id: "x".into(),
        });
        s.groups.push("terminals".into());
        s.active_keymaps.push("terminal".into());
    });
    let dict = h.status_dict();
    let mut keys: Vec<&str> = dict.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, CONTRACT_KEYS);
    let types: BTreeMap<&str, String> = dict
        .iter()
        .map(|(k, v)| (k.as_str(), v.value_signature().to_string()))
        .collect();
    let expected = [
        ("active_keymaps", "as"),
        ("config_error", "s"),
        ("context", "s"),
        ("desktop", "s"),
        ("desktop_version", "s"),
        ("devices", "aa{sv}"),
        ("distro", "s"),
        ("enabled", "b"),
        ("features", "a{sb}"),
        ("focus", "(sss)"),
        ("groups", "as"),
        ("keymap_generation", "t"),
        ("screen_focus", "b"),
        ("setting_choices", "a{sas}"),
        ("settings", "a{sv}"),
        ("version", "s"),
    ];
    assert_eq!(
        types,
        expected
            .into_iter()
            .map(|(k, v)| (k, v.to_owned()))
            .collect()
    );
    // keys.md: no key events cross this interface. The one integer
    // allowed is `keymap_generation`, a counter of config changes (C1-f),
    // not a key code; it is checked by name above to be exactly `t`, and
    // every other value still holds only strings and booleans.
    let mut sigs = Vec::new();
    for (k, v) in &dict {
        if k != "keymap_generation" {
            signatures(v, &mut sigs);
        }
    }
    for sig in sigs {
        assert!(
            sig.chars().all(|c| "sbav{}()".contains(c)),
            "only strings and booleans in Status, found {sig}"
        );
    }
    let device = match &*dict["devices"] {
        Value::Array(a) => match &a[0] {
            Value::Dict(d) => d.iter().map(|(k, _)| k.to_string()).collect::<Vec<_>>(),
            v => panic!("{v:?}"),
        },
        v => panic!("{v:?}"),
    };
    let mut device = device;
    device.sort();
    assert_eq!(
        device,
        [
            "\"class\"",
            "\"grabbed\"",
            "\"id\"",
            "\"kbtype\"",
            "\"name\""
        ]
    );
}

#[test]
fn status_lists_every_feature_setting_and_choice() {
    let h = Harness::start("status-complete");
    let dict = h.status_dict();
    let features: std::collections::HashMap<String, bool> =
        dict["features"].try_clone().unwrap().try_into().unwrap();
    assert_eq!(features.len(), Feature::ALL.len());
    assert!(features.values().all(|&on| on), "all default to on");
    let settings: cabbie_dbus::status::Dict =
        dict["settings"].try_clone().unwrap().try_into().unwrap();
    assert_eq!(settings.len(), Setting::ALL.len());
    let choices: std::collections::HashMap<String, Vec<String>> = dict["setting_choices"]
        .try_clone()
        .unwrap()
        .try_into()
        .unwrap();
    let enums: Vec<_> = Setting::ALL
        .iter()
        .filter(|s| s.choices().is_some())
        .collect();
    assert_eq!(choices.len(), enums.len());
    for s in enums {
        assert_eq!(
            choices[s.name()],
            s.choices().unwrap(),
            "{s}: display order"
        );
    }
    let status = Status::from_dict(&dict).unwrap();
    assert_eq!(status.engine.context, Context::Gui);
}
