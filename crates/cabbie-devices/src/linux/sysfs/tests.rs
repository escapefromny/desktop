use super::*;
use crate::fixtures;
use crate::linux::fake_tree::FakeTree;
use std::fs;

#[test]
fn facts_round_trip_through_a_sysfs_tree() {
    let tree = FakeTree::new("roundtrip");
    let devices = [
        ("event3", fixtures::laptop_keyboard()),
        ("event4", fixtures::magic_keyboard()),
        ("event9", fixtures::combo_receiver()),
        ("event20", fixtures::rustdesk()),
        ("event5", fixtures::mouse()),
        ("event6", fixtures::touchpad()),
        ("event2", fixtures::power_button()),
    ];
    for (event, f) in &devices {
        tree.add(event, f);
    }
    let roots = tree.roots();
    for (event, f) in &devices {
        let got = read_facts(&roots, event).unwrap();
        let want = DeviceFacts {
            node: format!("/dev/input/{event}"),
            ..f.clone()
        };
        assert_eq!(got, want, "{event}");
        assert_eq!(read_name(&roots, event).unwrap(), f.name);
    }
}

#[test]
fn event_nodes_are_listed_in_numeric_order_without_other_entries() {
    let tree = FakeTree::new("list");
    for event in ["event10", "event2", "event1"] {
        tree.add(event, &fixtures::mouse_at(event));
    }
    let input = tree.root.join("dev/input");
    fs::write(input.join("mice"), "").unwrap();
    fs::write(input.join("js0"), "").unwrap();
    fs::create_dir_all(input.join("by-path")).unwrap();
    assert_eq!(
        event_nodes(&tree.roots()).unwrap(),
        ["event1", "event2", "event10"]
    );
}

#[test]
fn a_missing_input_dir_is_an_error() {
    let tree = FakeTree::new("nodir");
    fs::remove_dir_all(tree.root.join("dev/input")).unwrap();
    assert_eq!(
        event_nodes(&tree.roots()).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
}

#[test]
fn optional_attributes_may_be_missing() {
    let tree = FakeTree::new("optional");
    tree.add("event5", &fixtures::mouse());
    for attr in [
        "phys",
        "uniq",
        "capabilities/abs",
        "capabilities/rel",
        "capabilities/led",
    ] {
        tree.remove("event5", attr);
    }
    let f = read_facts(&tree.roots(), "event5").unwrap();
    assert_eq!(f.phys, "");
    assert_eq!(f.uniq, "");
    assert!(f.caps.abs.is_empty() && f.caps.rel.is_empty() && f.caps.led.is_empty());
    assert!(!f.caps.key.is_empty());
}

#[test]
fn a_missing_device_or_required_attribute_is_an_error() {
    let tree = FakeTree::new("required");
    let roots = tree.roots();
    assert_eq!(
        read_facts(&roots, "event7").unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        read_name(&roots, "event7").unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    tree.add("event5", &fixtures::mouse());
    tree.remove("event5", "name");
    assert_eq!(
        read_facts(&roots, "event5").unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    tree.set("event5", "name", "M\n");
    tree.remove("event5", "id/vendor");
    assert_eq!(
        read_facts(&roots, "event5").unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
}

#[test]
fn malformed_attributes_are_invalid_data() {
    let tree = FakeTree::new("malformed");
    let roots = tree.roots();
    tree.add("event5", &fixtures::mouse());
    tree.set("event5", "id/vendor", "zz\n");
    assert_eq!(
        read_facts(&roots, "event5").unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    tree.set("event5", "id/vendor", "046d\n");
    tree.set("event5", "capabilities/key", "not hex\n");
    assert_eq!(
        read_facts(&roots, "event5").unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    tree.set("event5", "capabilities/key", "\n");
    assert_eq!(
        read_facts(&roots, "event5").unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
}

#[test]
fn names_keep_inner_whitespace() {
    let tree = FakeTree::new("names");
    tree.add("event5", &fixtures::mouse());
    tree.set("event5", "name", "  odd  name \n");
    assert_eq!(read_name(&tree.roots(), "event5").unwrap(), "  odd  name ");
}

#[test]
fn by_id_links_are_matched_by_target_and_sorted() {
    let tree = FakeTree::new("byid");
    let mut kb = fixtures::magic_keyboard();
    kb.by_id = vec![
        "/dev/input/by-id/usb-b-event-kbd".into(),
        "/dev/input/by-id/usb-a-event-kbd".into(),
    ];
    tree.add("event4", &kb);
    let mut other = fixtures::mouse();
    other.by_id = vec!["/dev/input/by-id/usb-mouse-event-mouse".into()];
    tree.add("event40", &other);
    let f = read_facts(&tree.roots(), "event4").unwrap();
    assert_eq!(
        f.by_id,
        [
            "/dev/input/by-id/usb-a-event-kbd",
            "/dev/input/by-id/usb-b-event-kbd"
        ]
    );
}

#[test]
fn event_names_of_node_paths() {
    assert_eq!(event_name(Path::new("/dev/input/event3")), Some("event3"));
    assert_eq!(event_name(Path::new("event12")), Some("event12"));
    for bad in ["/dev/input/mice", "/dev/input/", "/dev/input/event", ""] {
        assert_eq!(event_name(Path::new(bad)), None, "{bad:?}");
    }
}

#[test]
fn default_roots_are_the_real_ones() {
    let r = Roots::default();
    assert_eq!(r.sys, Path::new("/sys"));
    assert_eq!(r.node("event3"), Path::new("/dev/input/event3"));
}
