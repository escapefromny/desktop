//! Keymap files: order, lookup, conditions and origins.

mod common;

use std::cell::RefCell;
use std::path::Path;

use cabbie_config::{Action, Config, InputCombo, Location, OutputChord};
use common::*;

fn combo(s: &str) -> InputCombo {
    s.parse().unwrap()
}

fn chord(s: &str) -> Action {
    Action::Chord(s.parse::<OutputChord>().unwrap())
}

const GROUPS: &str = "[app]\nterminals = [\"kitty\"]\n";

fn two_files() -> Config {
    load(&[
        ("groups.toml", GROUPS),
        (
            "keymaps/10-terminal.toml",
            "[[keymap]]\nname = \"Terminal\"\nwhen = { app = \"@terminals\" }\n[keymap.map]\n\"Cmd-C\" = \"Shift-Ctrl-C\"\n\n[[keymap]]\nname = \"Placeholder\"\n",
        ),
        (
            "keymaps/90-general.toml",
            "[[keymap]]\nname = \"General\"\n[keymap.map]\n\"Cmd-C\" = \"Ctrl-C\"\n\"Cmd-V\" = \"Ctrl-V\"\n",
        ),
    ])
}

#[test]
fn keymaps_keep_file_then_table_order() {
    let cfg = two_files();
    let names: Vec<&str> = cfg.keymaps().iter().map(|k| k.name()).collect();
    assert_eq!(names, ["Terminal", "Placeholder", "General"]);
    let placeholder = &cfg.keymaps()[1];
    assert!(placeholder.is_empty());
    assert_eq!(placeholder.len(), 0);
    assert!(placeholder.when().is_always());
    let general = &cfg.keymaps()[2];
    assert_eq!(general.len(), 2);
    let entries: Vec<String> = general.entries().map(|(c, _)| c.to_string()).collect();
    assert_eq!(entries, ["Cmd-C", "Cmd-V"]);
}

#[test]
fn origins_point_at_the_table_header() {
    let cfg = two_files();
    let o = cfg.keymaps()[1].origin();
    assert_eq!(o.path(), Path::new("keymaps/10-terminal.toml"));
    assert_eq!(o.location(), Location { line: 7, column: 1 });
    assert_eq!(o.to_string(), "keymaps/10-terminal.toml:7:1");
}

#[test]
fn lookup_takes_the_first_active_keymap_with_the_combo() {
    let cfg = two_files();
    let terminal = World::new().app("kitty");
    let other = World::new().app("gedit");
    let hit = |w: &World, c: &str| {
        cfg.lookup(&combo(c), |k| w.matches(k.when()))
            .map(|(k, a)| (k.name().to_owned(), a.clone()))
    };
    assert_eq!(
        hit(&terminal, "Cmd-C"),
        Some(("Terminal".into(), chord("Shift-Ctrl-C")))
    );
    assert_eq!(
        hit(&other, "Cmd-C"),
        Some(("General".into(), chord("Ctrl-C")))
    );
    assert_eq!(
        hit(&terminal, "Cmd-V"),
        Some(("General".into(), chord("Ctrl-V")))
    );
    assert_eq!(hit(&terminal, "Cmd-X"), None);
    assert!(cfg.lookup(&combo("Cmd-C"), |_| false).is_none());
}

#[test]
fn lookup_asks_only_keymaps_with_the_combo_and_stops_at_the_first_yes() {
    let cfg = two_files();
    let asked = RefCell::new(Vec::new());
    let found = cfg.lookup(&combo("Cmd-C"), |k| {
        asked.borrow_mut().push(k.name().to_owned());
        k.name() == "Terminal"
    });
    assert_eq!(found.unwrap().0.name(), "Terminal");
    assert_eq!(*asked.borrow(), ["Terminal"]);
    asked.borrow_mut().clear();
    cfg.lookup(&combo("Cmd-V"), |k| {
        asked.borrow_mut().push(k.name().to_owned());
        false
    });
    assert_eq!(
        *asked.borrow(),
        ["General"],
        "Terminal and Placeholder have no Cmd-V"
    );
}

#[test]
fn combos_are_canonical_and_sided_roles_are_distinct() {
    let cfg = load(&[(
        "keymaps/t.toml",
        "[[keymap]]\nname = \"t\"\n[keymap.map]\n\"shift-cmd-a\" = \"A\"\n\"LCmd-A\" = \"B\"\n\"RCmd-A\" = \"C\"\n\"Cmd-A\" = \"D\"\n",
    )]);
    let k = &cfg.keymaps()[0];
    assert_eq!(k.get(&combo("Cmd-Shift-A")), Some(&chord("A")));
    assert_eq!(k.get(&combo("LCmd-A")), Some(&chord("B")));
    assert_eq!(k.get(&combo("RCmd-A")), Some(&chord("C")));
    assert_eq!(k.get(&combo("Cmd-A")), Some(&chord("D")));
    assert_eq!(k.len(), 4);
}

#[test]
fn a_keymap_when_uses_groups_states_and_settings() {
    let cfg = load(&[
        ("groups.toml", GROUPS),
        ("settings.toml", "[state.rename]\ndefault = false\n"),
        (
            "keymaps/t.toml",
            "[[keymap]]\nname = \"t\"\nwhen = { app = \"@terminals\", state = { rename = true }, setting = { option_chars = \"us\" } }\n",
        ),
    ]);
    let when = cfg.keymaps()[0].when();
    let mut w = World::new().app("kitty");
    assert!(!w.matches(when), "rename starts false");
    w.state = vec![cabbie_config::StateValue::Bool(true)];
    assert!(w.matches(when));
    assert!(!World::new().app("gedit").matches(when));
}

#[test]
fn empty_files_are_allowed() {
    let cfg = load(&[
        ("keymaps/blank.toml", ""),
        ("modmaps/blank.toml", "# nothing\n"),
    ]);
    assert!(cfg.keymaps().is_empty());
    assert!(cfg.modmaps().is_empty());
}
