//! [`udev_ready`]: a node is ready once udev has written its database
//! entry (R-R2-B-1).

use std::fs;

use super::*;
use crate::fixtures::magic_keyboard;
use crate::linux::fake_tree::FakeTree;

/// A fake tree with `event4` whose `dev` attribute is `dev`, and an empty
/// udev database directory inside it.
fn tree(dev: Option<&str>) -> (FakeTree, PathBuf) {
    let tree = FakeTree::new("udev");
    tree.add("event4", &magic_keyboard());
    if let Some(text) = dev {
        fs::write(tree.root.join("sys/class/input/event4/dev"), text).unwrap();
    }
    let data = tree.root.join("run/udev/data");
    fs::create_dir_all(&data).unwrap();
    (tree, data)
}

#[test]
fn a_node_is_ready_once_udev_has_written_its_entry() {
    let (tree, data) = tree(Some("13:68\n"));
    assert!(!udev_ready(&tree.roots(), &data, "event4"), "no entry yet");
    // Entries for other nodes do not count.
    fs::write(data.join("c13:67"), "").unwrap();
    fs::write(data.join("+input:input68"), "").unwrap();
    assert!(!udev_ready(&tree.roots(), &data, "event4"));
    fs::write(data.join("c13:68"), "E:ID_INPUT=1\n").unwrap();
    assert!(udev_ready(&tree.roots(), &data, "event4"));
}

#[test]
fn with_no_udev_database_there_is_nothing_to_wait_for() {
    let (tree, data) = tree(Some("13:68\n"));
    fs::remove_dir_all(&data).unwrap();
    assert!(udev_ready(&tree.roots(), &data, "event4"));
}

#[test]
fn a_missing_or_odd_dev_attribute_does_not_hold_the_node_back() {
    // Gone, or not a node number: opening it reports what is wrong.
    for dev in [
        None,
        Some("\n"),
        Some("13\n"),
        Some("13:\n"),
        Some("a:b\n"),
        Some("13:6/8\n"),
    ] {
        let (tree, data) = tree(dev);
        assert!(udev_ready(&tree.roots(), &data, "event4"), "{dev:?}");
    }
    let (tree, data) = tree(Some("13:68\n"));
    assert!(udev_ready(&tree.roots(), &data, "event99"), "no such node");
}
