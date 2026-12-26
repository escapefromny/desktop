use super::*;

fn apple() -> DeviceFacts {
    DeviceFacts {
        node: "/dev/input/event4".into(),
        by_id: vec![
            "/dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-event-kbd".into(),
            "/dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-if01-event-kbd".into(),
        ],
        devpath: "/devices/pci0000:00/0000:00:14.0/usb1/1-1/1-1:1.0/input/input4".into(),
        name: "Apple Inc. Magic Keyboard".into(),
        phys: "usb-0000:00:14.0-1/input0".into(),
        uniq: "F0B3EC0AA1B2".into(),
        bus: 0x3,
        vendor: 0x05ac,
        product: 0x029c,
        version: 0x0111,
        ..DeviceFacts::default()
    }
}

#[test]
fn fnv1a_reference_values() {
    // Published FNV-1a 32-bit test vectors.
    assert_eq!(name_hash(""), 0x811c_9dc5);
    assert_eq!(name_hash("a"), 0xe40c_292c);
    assert_eq!(name_hash("foobar"), 0xbf9c_f968);
}

#[test]
fn synthetic_ids_pad_every_field() {
    let f = apple();
    let id = synthetic_id(&f);
    assert_eq!(
        id,
        format!(
            "b0003:v05ac:p029c:e0111:n{:08x}",
            name_hash("Apple Inc. Magic Keyboard")
        )
    );
    assert_eq!(
        synthetic_id_with_phys(&f),
        format!("{id}@usb-0000:00:14.0-1/input0")
    );
    let no_phys = DeviceFacts {
        phys: String::new(),
        ..apple()
    };
    assert_eq!(synthetic_id_with_phys(&no_phys), synthetic_id(&no_phys));
}

#[test]
fn a_device_matches_its_own_ids() {
    let f = apple();
    assert!(matches(&DeviceMatch::Id(synthetic_id(&f)), &f));
    assert!(matches(&DeviceMatch::Id(synthetic_id_with_phys(&f)), &f));
}

#[test]
fn id_fields_compare_as_numbers() {
    let f = apple();
    let hash = name_hash(&f.name);
    for rule in [
        format!("b3:v5ac:p29c:e111:n{hash:x}"),
        format!("b0003:v05AC:p029C:e0111:n{hash:X}"),
        format!("b000003:v05ac:p029c:e0111:n{hash:08x}@usb-0000:00:14.0-1/input0"),
    ] {
        assert!(matches(&DeviceMatch::Id(rule.clone()), &f), "{rule}");
    }
}

#[test]
fn id_mismatches() {
    let f = apple();
    let hash = name_hash(&f.name);
    for rule in [
        format!("b0005:v05ac:p029c:e0111:n{hash:08x}"),
        format!("b0003:v05ad:p029c:e0111:n{hash:08x}"),
        format!("b0003:v05ac:p029d:e0111:n{hash:08x}"),
        format!("b0003:v05ac:p029c:e0112:n{hash:08x}"),
        format!("b0003:v05ac:p029c:e0111:n{:08x}", hash ^ 1),
        format!("b0003:v05ac:p029c:e0111:n{hash:08x}@usb-0000:00:14.0-2/input0"),
        // Malformed rules never match.
        format!("b0003:v05ac:p029c:e0111:n{hash:08x}@"),
        format!("b0003:v05ac:p029c:e0111:n{hash:08x}:x1"),
        "b0003:v05ac:p029c:e0111".to_owned(),
        "v05ac:b0003:p029c:e0111:n0".to_owned(),
        format!("b:v05ac:p029c:e0111:n{hash:08x}"),
        format!("b0003:v05ac:p029c:e0111:n1{hash:08x}"),
        String::new(),
    ] {
        assert!(!matches(&DeviceMatch::Id(rule.clone()), &f), "{rule}");
    }
}

#[test]
fn the_name_hash_separates_devices_with_equal_ids() {
    let a = apple();
    let b = DeviceFacts {
        name: "Apple Inc. Magic Keyboard (2)".into(),
        ..apple()
    };
    assert!(!matches(&DeviceMatch::Id(synthetic_id(&a)), &b));
}

#[test]
fn names_compare_exactly() {
    let f = apple();
    assert!(matches(
        &DeviceMatch::Name("Apple Inc. Magic Keyboard".into()),
        &f
    ));
    for other in [
        "apple inc. magic keyboard",
        "Apple Inc. Magic",
        "",
        " Apple Inc. Magic Keyboard",
    ] {
        assert!(!matches(&DeviceMatch::Name(other.into()), &f), "{other:?}");
    }
}

#[test]
fn paths_match_the_node_and_every_by_id_link() {
    let f = apple();
    for path in [
        "/dev/input/event4",
        "/dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-event-kbd",
        "/dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-if01-event-kbd",
    ] {
        assert!(matches(&DeviceMatch::Path(path.into()), &f), "{path}");
    }
    for path in ["/dev/input/event5", "/dev/input/by-id/other", "event4", ""] {
        assert!(!matches(&DeviceMatch::Path(path.into()), &f), "{path}");
    }
}

#[test]
fn uniq_compares_exactly_and_empty_never_matches() {
    let f = apple();
    assert!(matches(&DeviceMatch::Uniq("F0B3EC0AA1B2".into()), &f));
    assert!(!matches(&DeviceMatch::Uniq("f0b3ec0aa1b2".into()), &f));
    let no_uniq = DeviceFacts {
        uniq: String::new(),
        ..apple()
    };
    assert!(!matches(&DeviceMatch::Uniq(String::new()), &no_uniq));
}

#[test]
fn first_match_takes_rule_order() {
    let f = apple();
    let rules = [
        DeviceMatch::Name("other".into()),
        DeviceMatch::Uniq("F0B3EC0AA1B2".into()),
        DeviceMatch::Path("/dev/input/event4".into()),
    ];
    assert_eq!(first_match(&rules, &f), Some(&rules[1]));
    assert_eq!(first_match(&rules[..1], &f), None);
    assert_eq!(first_match(&[], &f), None);
}

#[test]
fn rules_show_their_kind() {
    assert_eq!(
        ShowRule(&DeviceMatch::Name("A \"b\"".into())).to_string(),
        r#"name "A \"b\"""#
    );
    assert_eq!(
        ShowRule(&DeviceMatch::Path("/p".into())).to_string(),
        r#"path "/p""#
    );
    assert_eq!(
        ShowRule(&DeviceMatch::Id("b1".into())).to_string(),
        r#"id "b1""#
    );
    assert_eq!(
        ShowRule(&DeviceMatch::Uniq("u".into())).to_string(),
        r#"uniq "u""#
    );
}
