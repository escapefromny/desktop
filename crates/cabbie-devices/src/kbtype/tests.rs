use super::*;
use crate::fixtures::*;

fn named(name: &str) -> DeviceFacts {
    DeviceFacts {
        name: name.into(),
        ..magic_keyboard()
    }
}

fn label() -> Settings {
    settings("")
}

fn position() -> Settings {
    settings("[settings]\npc_layout = \"position\"\n")
}

#[test]
fn default_pc_layout_is_label() {
    assert_eq!(label().pc_layout, cabbie_config::settings::PcLayout::Label);
}

#[test]
fn every_name_pattern_has_a_sample() {
    use KbType::*;
    let samples: &[(&str, Option<KbType>)] = &[
        ("IBM Enhanced 101/102-Key Keyboard", Some(Ibm)),
        ("IBM Model F Keyboard", Some(Ibm)),
        ("Unicomp IBM Model M", Some(Ibm)),
        ("IBM Rapid Access Keyboard II", Some(Ibm)),
        ("IBM Space Saver II", Some(Ibm)),
        ("Google Inc. Hammer Keyboard", Some(Chromebook)),
        ("AT Translated Set 2 keyboard", None),
        (
            "Griffin Technology, Inc. iMate, USB To ADB Adaptor",
            Some(Apple),
        ),
        ("HP TouchPad Wireless Keyboard", Some(Apple)),
        ("Apple Magic Keyboard", Some(Apple)),
        ("Magic Keyboard with Numeric Keypad", Some(Apple)),
        ("Mitsumi Electric Apple Extended USB Keyboard", Some(Apple)),
        ("MX Keys Mac Keyboard", Some(Apple)),
        ("USB to ADB Adapter", Some(Apple)),
    ];
    let mut covered = 0;
    for &(name, want) in samples {
        let (got, step) = detect(&named(name), &DeviceRules::default());
        assert_eq!(got, want, "{name}");
        match want {
            Some(_) => assert!(matches!(step, Step::NamePattern(_)), "{name}: {step:?}"),
            None => assert_eq!(step, Step::PcLayout, "{name}"),
        }
        covered += 1;
    }
    let total: usize = PATTERNS.iter().map(|(_, p)| p.len()).sum();
    // Two Apple samples share the magic-keyboard pattern.
    assert_eq!(covered, total + 1);
}

#[test]
fn patterns_ignore_case_and_allow_anything_between_words() {
    for name in [
        "MAGIC KEYBOARD",
        "magickeyboard",
        "Apple Inc. Magic Keyboard",
        "magic-ish keyboard x",
    ] {
        assert_eq!(
            detect(&named(name), &DeviceRules::default()).0,
            Some(KbType::Apple),
            "{name}"
        );
    }
}

#[test]
fn pattern_words_must_appear_in_order() {
    assert_eq!(
        detect(&named("Keyboard Magic"), &DeviceRules::default()),
        (None, Step::PcLayout)
    );
    assert!(pattern_matches(&["a", "b"], "ab"));
    assert!(!pattern_matches(&["b", "a"], "ab"));
    assert!(!pattern_matches(&["aa", "a"], "aa"));
    assert!(pattern_matches(&[], "anything"));
}

#[test]
fn type_words_in_order() {
    let r = DeviceRules::default();
    let cases = [
        (
            "Lenovo IBM-style Keys",
            Some(KbType::Ibm),
            Step::TypeWord("ibm"),
        ),
        (
            "Some Chromebook Keys",
            Some(KbType::Chromebook),
            Step::TypeWord("chromebook"),
        ),
        ("Apple Keys", Some(KbType::Apple), Step::TypeWord("apple")),
        ("Keys for Windows", None, Step::PcLayout),
        // ibm is tried before apple.
        ("Apple and IBM", Some(KbType::Ibm), Step::TypeWord("ibm")),
        // windows is tried before apple, and is a PC keyboard.
        ("Windows Apple", None, Step::PcLayout),
    ];
    for (name, kbtype, step) in cases {
        assert_eq!(detect(&named(name), &r), (kbtype, step), "{name}");
    }
}

#[test]
fn name_patterns_come_before_type_words() {
    // "Google … Keyboard" is a Chromebook pattern; "apple" a later word.
    let (kb, step) = detect(&named("Google Apple Keyboard"), &DeviceRules::default());
    assert_eq!(kb, Some(KbType::Chromebook));
    assert_eq!(step, Step::NamePattern(&["google", "keyboard"]));
    // Patterns go IBM, Chromebook, Windows (PC), Apple.
    let (kb, _) = detect(
        &named("AT Translated Set 2 Magic Keyboard"),
        &DeviceRules::default(),
    );
    assert_eq!(kb, None);
}

#[test]
fn an_override_beats_the_name() {
    let r = rules("[[devices.override]]\nname = \"Apple Inc. Magic Keyboard\"\nkbtype = \"ibm\"\n");
    let (kb, step) = detect(&magic_keyboard(), &r);
    assert_eq!(kb, Some(KbType::Ibm));
    assert_eq!(
        step,
        Step::Override(DeviceMatch::Name("Apple Inc. Magic Keyboard".into()))
    );
    // Overrides for other devices do not apply.
    assert_eq!(detect(&laptop_keyboard(), &r), (None, Step::PcLayout));
}

#[test]
fn the_first_matching_override_wins() {
    let r = rules(
        "[[devices.override]]\nuniq = \"F0B3EC0AA1B2\"\nkbtype = \"chromebook\"\n\
         [[devices.override]]\nname = \"Apple Inc. Magic Keyboard\"\nkbtype = \"windows\"\n",
    );
    assert_eq!(detect(&magic_keyboard(), &r).0, Some(KbType::Chromebook));
}

#[test]
fn kbtype_override_beats_everything() {
    let s = settings("[settings]\nkbtype_override = \"chromebook\"\n");
    let r = rules("[[devices.override]]\nname = \"Apple Inc. Magic Keyboard\"\nkbtype = \"ibm\"\n");
    for f in [magic_keyboard(), laptop_keyboard(), named("IBM Model M")] {
        assert_eq!(
            resolve(&f, &r, &s),
            (KbType::Chromebook, Step::Forced),
            "{}",
            f.name
        );
    }
}

#[test]
fn pc_keyboards_follow_pc_layout() {
    let r = DeviceRules::default();
    for f in [
        laptop_keyboard(),
        keychron(true),
        keychron(false),
        combo_receiver(),
        named("Keys for Windows"),
    ] {
        assert_eq!(
            resolve(&f, &r, &label()),
            (KbType::Apple, Step::PcLayout),
            "{}",
            f.name
        );
        assert_eq!(
            resolve(&f, &r, &position()),
            (KbType::Windows, Step::PcLayout),
            "{}",
            f.name
        );
    }
}

#[test]
fn detected_types_ignore_pc_layout() {
    let r = DeviceRules::default();
    for s in [label(), position()] {
        assert_eq!(resolve(&magic_keyboard(), &r, &s).0, KbType::Apple);
        assert_eq!(resolve(&named("IBM Model M"), &r, &s).0, KbType::Ibm);
    }
    let win = rules(
        "[[devices.override]]\nname = \"AT Translated Set 2 keyboard\"\nkbtype = \"windows\"\n",
    );
    assert_eq!(
        resolve(&laptop_keyboard(), &win, &label()).0,
        KbType::Windows
    );
}

#[test]
fn the_keychron_needs_no_override_in_either_mode() {
    for mac in [true, false] {
        assert_eq!(
            resolve(&keychron(mac), &DeviceRules::default(), &label()).0,
            KbType::Apple
        );
    }
}

#[test]
fn steps_read_well() {
    assert_eq!(Step::Forced.to_string(), "kbtype_override");
    assert_eq!(
        Step::Override(DeviceMatch::Name("K".into())).to_string(),
        "devices.override name \"K\""
    );
    assert_eq!(
        Step::NamePattern(&["magic", "keyboard"]).to_string(),
        "name pattern \"magic … keyboard\""
    );
    assert_eq!(
        Step::TypeWord("ibm").to_string(),
        "type word \"ibm\" in the name"
    );
    assert_eq!(Step::PcLayout.to_string(), "PC keyboard, by pc_layout");
}
