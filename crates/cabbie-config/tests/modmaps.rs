//! Modmap files: targets, multipurpose keys and order.

mod common;

use cabbie_config::{Key, ModTarget, ModmapKind, Multipurpose, Role};
use common::*;

fn key(name: &str) -> Key {
    Key::from_name(name).unwrap()
}

const FILE: &str = r#"
[[multipurpose]]
name = "Caps"
when = { kbtype = "apple" }
[multipurpose.map]
CAPSLOCK = { tap = "ESC", hold = "Cmd" }
ENTER = { tap = "Enter", hold = "RCtrl" }
F13 = { tap = "Fn", hold = "Fn" }

[[modmap]]
name = "Plain"
[modmap.map]
LEFTALT = "Cmd"
RIGHTALT = "roption"
kp1 = "1"
F14 = "fn"
"#;

#[test]
fn modmap_and_multipurpose_tables_keep_file_order_across_files() {
    let cfg = load(&[
        ("modmaps/10-a.toml", FILE),
        (
            "modmaps/20-b.toml",
            "[[modmap]]\nname = \"B1\"\n[[multipurpose]]\nname = \"B2\"\n[[modmap]]\nname = \"B3\"\n",
        ),
    ]);
    let names: Vec<&str> = cfg.modmaps().iter().map(|m| m.name()).collect();
    assert_eq!(names, ["Caps", "Plain", "B1", "B2", "B3"]);
    assert!(matches!(cfg.modmaps()[3].kind(), ModmapKind::Multipurpose(m) if m.is_empty()));
    assert!(matches!(cfg.modmaps()[4].kind(), ModmapKind::Plain(m) if m.is_empty()));
    assert_eq!(
        cfg.modmaps()[1].origin().to_string(),
        "modmaps/10-a.toml:10:1"
    );
}

#[test]
fn multipurpose_taps_are_keys_and_holds_are_keys_or_roles() {
    let cfg = load(&[("modmaps/a.toml", FILE)]);
    let caps = &cfg.modmaps()[0];
    let ModmapKind::Multipurpose(map) = caps.kind() else {
        panic!("not multipurpose")
    };
    assert_eq!(
        map[&Key::CAPSLOCK],
        Multipurpose {
            tap: Key::ESC,
            hold: ModTarget::Role(Role::Cmd)
        }
    );
    assert_eq!(
        map[&Key::ENTER],
        Multipurpose {
            tap: Key::ENTER,
            hold: ModTarget::Role(Role::RCtrl)
        }
    );
    assert_eq!(
        map[&key("F13")],
        Multipurpose {
            tap: key("FN"),
            hold: ModTarget::Role(Role::Fn)
        },
        "G4: a tap of Fn is the FN key; a hold of Fn is the role"
    );
    assert!(caps.maps(Key::CAPSLOCK));
    assert!(!caps.maps(Key::TAB));
    let mut w = World::new();
    assert!(w.matches(caps.when()));
    w.kbtype = cabbie_config::KbType::Windows;
    assert!(!w.matches(caps.when()));
}

#[test]
fn plain_targets_are_roles_first_then_keys() {
    let cfg = load(&[("modmaps/a.toml", FILE)]);
    let plain = &cfg.modmaps()[1];
    let ModmapKind::Plain(map) = plain.kind() else {
        panic!("not plain")
    };
    assert_eq!(map[&Key::LEFTALT], ModTarget::Role(Role::Cmd));
    assert_eq!(map[&Key::RIGHTALT], ModTarget::Role(Role::ROption));
    assert_eq!(map[&key("KP1")], ModTarget::Key(key("1")));
    assert_eq!(map[&key("F14")], ModTarget::Role(Role::Fn));
    assert_eq!(map.len(), 4);
    assert!(plain.when().is_always());
}

#[test]
fn a_duplicate_key_is_reported_at_the_later_one() {
    assert_eq!(
        errors(&[(
            "modmaps/a.toml",
            "[[modmap]]\nname = \"m\"\n[modmap.map]\na = \"B\"\nA = \"C\"\n",
        )]),
        ["modmaps/a.toml:5:1: `A` is the same key as `a` on line 4"]
    );
}

#[test]
fn every_left_only_role_is_rejected_as_a_target() {
    for role in ["LCmd", "LOption", "LCtrl", "LShift"] {
        let file = format!("[[modmap]]\nname = \"m\"\n[modmap.map]\nTAB = \"{role}\"\n");
        let base = &role[1..];
        assert_eq!(
            errors(&[("modmaps/a.toml", &file)]),
            [format!(
                "modmaps/a.toml:4:7: `{role}` only works on the left side of a keymap entry; a modmap target uses `{base}`"
            )]
        );
    }
}
