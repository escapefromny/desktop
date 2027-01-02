//! Messages made in code: what encoding refuses, the handshake, errors.
use serde_json::{Map, Value, json};

use crate::protocol::{
    AppState, Config, DecodeError, Display, Does, Drag, Face, Hello, HostMessage, Item, Layer,
    MAX_LINE_BYTES, MenuEntry, Page, PageKind, ProgramMessage, Reject, Screen, Tile, VERSION, View,
    decode_host, decode_program, first_line_from_host,
};

fn screen(width: f64) -> HostMessage {
    HostMessage::Screen(Screen {
        width,
        height: 800.0,
        scale: 1.0,
        work: [0.0, 0.0, 1.0, 1.0],
    })
}

fn rejected(m: &HostMessage) -> DecodeError {
    m.encode().expect_err("refused").0
}

#[test]
fn encoding_refuses_what_the_other_end_would_reject() {
    for width in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -1.0] {
        let e = rejected(&screen(width));
        assert_eq!(
            (e.reject, e.at.as_deref()),
            (Reject::BadField, Some("width")),
            "{width}"
        );
    }
    let config_at = |icon_size, magnification, opacity, grid_opacity| {
        HostMessage::Config(Config {
            icon_size,
            magnification,
            show_indicators: true,
            animate_opening: true,
            opacity,
            grid_opacity,
        })
    };
    let config = |icon_size, magnification| config_at(icon_size, magnification, 55, 82);
    for bad in [0, 1, 15, 129, u32::MAX] {
        assert_eq!(
            rejected(&config(bad, 88)).at.as_deref(),
            Some("iconSize"),
            "{bad}"
        );
    }
    for good in [16, 48, 128] {
        assert!(config(good, 88).encode().is_ok(), "{good}");
    }
    for bad in [1, 15, 129, u32::MAX] {
        assert_eq!(
            rejected(&config(48, bad)).at.as_deref(),
            Some("magnification"),
            "{bad}"
        );
    }
    for good in [0, 16, 88, 128] {
        assert!(config(48, good).encode().is_ok(), "{good}");
    }
    for bad in [101, u32::MAX] {
        assert_eq!(
            rejected(&config_at(48, 88, bad, 82)).at.as_deref(),
            Some("opacity"),
            "{bad}"
        );
        assert_eq!(
            rejected(&config_at(48, 88, 55, bad)).at.as_deref(),
            Some("gridOpacity"),
            "{bad}"
        );
    }
    for good in [0, 55, 100] {
        assert!(
            config_at(48, 88, good, 100 - good).encode().is_ok(),
            "{good}"
        );
    }
    let tile = |key: &str| Tile::Separator { key: key.into() };
    assert_eq!(
        rejected(&HostMessage::Tiles(vec![tile("a"), tile("")]))
            .at
            .as_deref(),
        Some("tiles[1].key")
    );
    let command = |c: Value| ProgramMessage::Command {
        key: "a".into(),
        command: c.as_object().cloned().unwrap(),
    };
    assert!(command(json!({"kind": "quit"})).encode().is_ok());
    assert_eq!(
        command(json!({"what": "quit"}))
            .encode()
            .unwrap_err()
            .0
            .at
            .as_deref(),
        Some("command")
    );
}

#[test]
fn encoding_refuses_a_line_over_the_cap() {
    let name = "x".repeat(MAX_LINE_BYTES);
    let m = HostMessage::Launched { key: name };
    assert_eq!(rejected(&m).reject, Reject::TooLong);
    let key = "x".repeat(MAX_LINE_BYTES - r#"{"key":"","type":"launched"}"#.len());
    let line = HostMessage::Launched { key }.encode().unwrap();
    assert_eq!(line.len(), MAX_LINE_BYTES);
}

#[test]
fn a_page_lists_no_more_than_its_total() {
    let item = Item {
        id: "file:///a".into(),
        label: "a".into(),
        icon: String::new(),
        does: Does::Open,
        fit: true,
    };
    let page = |total, items: usize| Page {
        key: "stack:a".into(),
        title: "A".into(),
        uri: Some("file:///".into()),
        kind: PageKind::Folder,
        usable: true,
        note: None,
        total,
        items: vec![item.clone(); items],
    };
    let stack = |p| HostMessage::Stack {
        view: View::Grid,
        display: Display::Folder,
        page: p,
    };
    assert!(stack(page(2, 2)).encode().is_ok());
    assert!(stack(page(3, 2)).encode().is_ok());
    assert_eq!(
        rejected(&stack(page(1, 2))).at.as_deref(),
        Some("page.total")
    );
    assert_eq!(
        rejected(&HostMessage::Subfolder(page(0, 1))).at.as_deref(),
        Some("page.total")
    );
}

#[test]
fn every_message_survives_encoding() {
    let layer = Layer {
        icon: "/i.svg".into(),
        x: -1.5,
        y: 2.0,
        size: 0.0,
        rotation: 370.0,
    };
    let host = [
        HostMessage::Hello { version: VERSION },
        HostMessage::Tiles(vec![
            Tile::App {
                key: "app:a".into(),
                name: "A".into(),
                icon: String::new(),
                state: AppState::Starting,
                normalize: false,
                files: true,
                drag: Drag::Pin,
            },
            Tile::Stack {
                key: "stack:a".into(),
                name: String::new(),
                face: Face::Icon {
                    icon: "/f.svg".into(),
                    glyph: Some(layer.clone()),
                    dimmed: true,
                },
                drag: Drag::Remove,
            },
            Tile::Stack {
                key: "stack:b".into(),
                name: "B".into(),
                face: Face::Pile {
                    layers: vec![layer],
                    dimmed: false,
                },
                drag: Drag::Stack,
            },
        ]),
        HostMessage::Menu {
            key: "a".into(),
            entries: vec![MenuEntry::Submenu {
                label: "O".into(),
                items: vec![
                    MenuEntry::Separator,
                    MenuEntry::Title {
                        label: String::new(),
                    },
                ],
            }],
        },
        HostMessage::Gap(Some(u32::MAX)),
        HostMessage::Gap(None),
        HostMessage::Close,
        HostMessage::Ping { id: 0 },
    ];
    for m in host {
        assert_eq!(decode_host(m.encode().unwrap().as_bytes()), Ok(m));
    }
    let program = [
        ProgramMessage::ShowApps,
        ProgramMessage::Remove {
            key: "app:a".into(),
        },
        ProgramMessage::Arrange {
            key: "app:a".into(),
            before: Some("app:b".into()),
        },
        ProgramMessage::Arrange {
            key: "app:a".into(),
            before: None,
        },
        ProgramMessage::DropFiles {
            key: "app:a".into(),
            files: vec![String::new(), "/a\nb".into()],
        },
        ProgramMessage::Command {
            key: "a".into(),
            command: Map::from_iter([("kind".to_string(), json!(""))]),
        },
    ];
    for m in program {
        let line = m.encode().unwrap();
        assert!(!line.contains('\n'), "{line}");
        assert_eq!(decode_program(line.as_bytes()), Ok(m));
    }
}

#[test]
fn the_tile_key_is_each_kinds_key() {
    let face = Face::Pile {
        layers: vec![],
        dimmed: false,
    };
    assert_eq!(Tile::Separator { key: "s".into() }.key(), "s");
    assert_eq!(
        Tile::Stack {
            key: "k".into(),
            name: "n".into(),
            face,
            drag: Drag::None,
        }
        .key(),
        "k"
    );
}

#[test]
fn the_program_checks_the_hosts_first_line() {
    let hello = |v: u32| format!(r#"{{"type":"hello","version":{v}}}"#);
    assert_eq!(
        first_line_from_host(hello(VERSION).as_bytes()),
        Hello::Matches
    );
    assert_eq!(
        first_line_from_host(hello(VERSION + 1).as_bytes()),
        Hello::Mismatch {
            version: VERSION + 1
        }
    );
    assert_eq!(
        first_line_from_host(hello(0).as_bytes()),
        Hello::Mismatch { version: 0 }
    );
    let Hello::NotHello(why) = first_line_from_host(br#"{"type":"close"}"#) else {
        panic!()
    };
    assert!(why.contains("close"), "{why}");
    let Hello::NotHello(why) = first_line_from_host(br#"{"type":"hello","version":"1"}"#) else {
        panic!()
    };
    assert!(why.contains("bad-field at version"), "{why}");
    assert!(matches!(first_line_from_host(b""), Hello::NotHello(_)));
    assert!(matches!(
        first_line_from_host(br#"{"type":"hello","version":1}x"#),
        Hello::NotHello(_)
    ));
}

#[test]
fn errors_say_what_failed() {
    let e = decode_host(br#"{"type":"tiles","tiles":[{"kind":"app"}]}"#).unwrap_err();
    assert_eq!(e.to_string(), "bad-field at tiles[0].key: missing");
    let e = decode_host(br#"{"type":"nope"}"#).unwrap_err();
    assert_eq!(
        e.to_string(),
        r#"unknown-type: host to program has no message "nope""#
    );
    let e = decode_program(br#"{"type":"tiles"}"#).unwrap_err();
    assert_eq!(
        e.to_string(),
        r#"unknown-type: program to host has no message "tiles""#
    );
    assert_eq!(
        decode_host(b"[1]").unwrap_err().to_string(),
        "not-object: got an array"
    );
    assert_eq!(
        decode_host(br#"{"type":3}"#).unwrap_err().to_string(),
        "no-type: type is a number"
    );
    assert_eq!(
        decode_host(b"\xff").unwrap_err().to_string(),
        "not-utf8: invalid UTF-8 after byte 0"
    );
    let e = rejected(&screen(f64::NAN));
    assert!(
        e.to_string()
            .starts_with("bad-field at width: expected a number more than 0"),
        "{e}"
    );
    let encode = screen(f64::NAN).encode().unwrap_err();
    assert!(
        encode
            .to_string()
            .starts_with("not encoded, the line would be rejected: bad-field at width"),
        "{encode}"
    );
}

#[test]
fn class_names_are_unique_and_read_back() {
    for r in Reject::ALL {
        assert_eq!(Reject::from_name(r.name()), Some(r));
    }
    assert_eq!(Reject::from_name("Too-Long"), None);
    let mut names: Vec<_> = Reject::ALL.iter().map(|r| r.name()).collect();
    names.dedup();
    assert_eq!(names.len(), Reject::ALL.len());
}
