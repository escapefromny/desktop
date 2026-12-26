//! The inventory's `settings/kbtype-names` (keys-inventory/settings.md,
//! Keyboard type): one case per shipped name pattern, plus the Keychron K3
//! under each `pc_layout`, with and without a `devices.override` entry.

use super::*;
use crate::fixtures::*;

/// The inventory's patterns, in its anchored form, and each one's type.
const INVENTORY: &[(&str, KbType)] = &[
    (
        ".*griffin.*technology,.*inc..*imate,.*usb.*to.*adb.*adaptor.*",
        KbType::Apple,
    ),
    (".*hp.*touchpad.*wireless.*keyboard.*", KbType::Apple),
    (".*magic.*keyboard.*", KbType::Apple),
    (".*magic.*keyboard.*with.*numeric.*keypad.*", KbType::Apple),
    (
        ".*mitsumi.*electric.*apple.*extended.*usb.*keyboard.*",
        KbType::Apple,
    ),
    (".*mx.*keys.*mac.*keyboard.*", KbType::Apple),
    (".*usb.*to.*adb.*adapt.*", KbType::Apple),
    (".*google.*keyboard.*", KbType::Chromebook),
    (".*ibm.*enhanced.*101/102-key.*keyboard.*", KbType::Ibm),
    (".*ibm.*model.*f.*", KbType::Ibm),
    (".*ibm.*model.*m.*", KbType::Ibm),
    (".*ibm.*rapid.*access.*keyboard.*", KbType::Ibm),
    (".*ibm.*space.*saver.*ii.*", KbType::Ibm),
    (".*at.*translated.*set.*2.*keyboard.*", KbType::Windows),
];

const KEYCHRON: &str = "Keychron Keychron K3";

/// The inventory's sample for a pattern: each `.*` replaced by one space,
/// the ends trimmed.
fn sample(pattern: &str) -> String {
    pattern.replace(".*", " ").trim().to_owned()
}

fn named(name: &str) -> DeviceFacts {
    DeviceFacts {
        name: name.into(),
        ..magic_keyboard()
    }
}

fn layout(pc_layout: &str) -> Settings {
    settings(&format!("[settings]\npc_layout = \"{pc_layout}\"\n"))
}

#[test]
fn samples_are_derived_as_the_inventory_says() {
    assert_eq!(
        sample(INVENTORY[0].0),
        "griffin technology, inc. imate, usb to adb adaptor"
    );
    assert_eq!(sample(".*ibm.*model.*m.*"), "ibm model m");
    assert_eq!(
        sample(".*at.*translated.*set.*2.*keyboard.*"),
        "at translated set 2 keyboard"
    );
}

#[test]
fn every_pattern_has_an_inventory_case() {
    let shipped: usize = PATTERNS.iter().map(|(_, p)| p.len()).sum();
    // The inventory lists `magic keyboard with numeric keypad` on its own;
    // `magic keyboard` already covers it, so it is not shipped separately.
    assert_eq!(INVENTORY.len(), shipped + 1);
}

#[test]
fn each_sample_resolves_to_its_patterns_type_by_name_pattern() {
    for &(pattern, want) in INVENTORY {
        if want == KbType::Windows {
            continue;
        }
        let name = sample(pattern);
        for pc_layout in ["label", "position"] {
            let (got, step) = resolve(&named(&name), &DeviceRules::default(), &layout(pc_layout));
            assert_eq!(got, want, "{name:?} under {pc_layout}");
            assert!(
                matches!(step, Step::NamePattern(_)),
                "{name:?} under {pc_layout}: {step:?}"
            );
        }
    }
}

#[test]
fn the_windows_sample_follows_pc_layout() {
    let name = sample(".*at.*translated.*set.*2.*keyboard.*");
    let rules = DeviceRules::default();
    assert_eq!(
        resolve(&named(&name), &rules, &layout("label")),
        (KbType::Apple, Step::PcLayout)
    );
    assert_eq!(
        resolve(&named(&name), &rules, &layout("position")),
        (KbType::Windows, Step::PcLayout)
    );
    // The default is `label`.
    assert_eq!(
        resolve(&named(&name), &rules, &settings("")).0,
        KbType::Apple
    );
}

#[test]
fn the_keychron_k3_without_an_override_follows_pc_layout() {
    let rules = DeviceRules::default();
    assert_eq!(
        resolve(&named(KEYCHRON), &rules, &layout("label")),
        (KbType::Apple, Step::PcLayout)
    );
    assert_eq!(
        resolve(&named(KEYCHRON), &rules, &layout("position")),
        (KbType::Windows, Step::PcLayout)
    );
}

#[test]
fn the_keychron_k3_with_an_override_is_apple_under_both_layouts() {
    let r = rules(&format!(
        "[[devices.override]]\nname = \"{KEYCHRON}\"\nkbtype = \"apple\"\n"
    ));
    for pc_layout in ["label", "position"] {
        let (got, step) = resolve(&named(KEYCHRON), &r, &layout(pc_layout));
        assert_eq!(got, KbType::Apple, "{pc_layout}");
        assert!(matches!(step, Step::Override(_)), "{pc_layout}: {step:?}");
    }
    // The entry names only that keyboard.
    let other = resolve(&named("Keychron K2"), &r, &layout("position"));
    assert_eq!(other, (KbType::Windows, Step::PcLayout));
}
