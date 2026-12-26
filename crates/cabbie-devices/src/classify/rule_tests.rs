//! Include, exclude and virtual-device rules.

use super::tests::{check, grab, no_rules};
use super::*;
use crate::fixtures::*;
use crate::rules::synthetic_id;

#[test]
fn a_bluetooth_keyboard_through_uhid_is_grabbed_like_any_other() {
    // keys.md: only uinput's /devices/virtual/input/ path makes a device
    // virtual. A uhid device reports its real bus and needs no rule.
    for kb in [ble_keyboard(), keychron(true), keychron(false)] {
        assert!(kb.devpath.starts_with("/devices/virtual/misc/uhid/"));
        check(
            &kb,
            &no_rules(),
            Class::Keyboard,
            grab(false),
            Reason::Keyboard,
        );
    }
    // Including it changes nothing; excluding it still wins.
    let r = rules("[devices]\ninclude = [\"MX Keys Mac Keyboard\"]\n");
    check(
        &ble_keyboard(),
        &r,
        Class::Keyboard,
        grab(false),
        Reason::Keyboard,
    );
    let r = rules("[devices]\nexclude = [\"MX Keys Mac Keyboard\"]\n");
    let rule = DeviceMatch::Name("MX Keys Mac Keyboard".into());
    check(
        &ble_keyboard(),
        &r,
        Class::Ignored,
        Handling::Leave,
        Reason::Excluded(rule),
    );
}

#[test]
fn a_uhid_device_on_the_virtual_bus_stays_virtual() {
    let mut vm = ble_keyboard();
    vm.bus = crate::BUS_VIRTUAL;
    check(
        &vm,
        &no_rules(),
        Class::Virtual,
        Handling::Leave,
        Reason::Virtual { bus: true },
    );
}

#[test]
fn a_vm_keyboard_on_the_virtual_bus_needs_an_include_rule() {
    let mut vm = laptop_keyboard();
    vm.name = "QEMU Virtio Keyboard".into();
    vm.bus = crate::BUS_VIRTUAL;
    vm.devpath = "/devices/pci0000:00/0000:00:0a.0/virtio2/input/input5".into();
    check(
        &vm,
        &no_rules(),
        Class::Virtual,
        Handling::Leave,
        Reason::Virtual { bus: true },
    );
    let r = rules("[devices]\ninclude = [\"QEMU Virtio Keyboard\"]\n");
    let rule = DeviceMatch::Name("QEMU Virtio Keyboard".into());
    check(
        &vm,
        &r,
        Class::Keyboard,
        grab(false),
        Reason::IncludedVirtual(rule),
    );
}

#[test]
fn an_include_rule_grabs_a_virtual_keyboard() {
    let r = rules("[devices]\ninclude = [\"RustDesk UInput Keyboard\"]\n");
    let rule = DeviceMatch::Name("RustDesk UInput Keyboard".into());
    check(
        &rustdesk(),
        &r,
        Class::Keyboard,
        grab(false),
        Reason::IncludedVirtual(rule),
    );
}

#[test]
fn an_included_virtual_combo_device_forwards_its_pointer() {
    let id = synthetic_id(&ydotool());
    let r = rules(&format!("[devices]\ninclude = [{{ id = \"{id}\" }}]\n"));
    let got = classify(&ydotool(), &r, &Mode::Normal);
    assert_eq!(got.class, Class::Keyboard);
    assert_eq!(got.handling, grab(true));
    assert_eq!(got.reason, Reason::IncludedVirtual(DeviceMatch::Id(id)));
}

#[test]
fn an_include_rule_on_a_virtual_non_input_device_changes_nothing() {
    let mut odd = power_button();
    odd.devpath = "/devices/virtual/input/input40".into();
    let r = rules("[devices]\ninclude = [\"Power Button\"]\n");
    check(&odd, &r, Class::Ignored, Handling::Leave, Reason::NotInput);
}

#[test]
fn include_rules_do_not_change_physical_devices() {
    let r = rules("[devices]\ninclude = [\"Apple Inc. Magic Keyboard\"]\n");
    check(
        &magic_keyboard(),
        &r,
        Class::Keyboard,
        grab(false),
        Reason::Keyboard,
    );
    check(
        &laptop_keyboard(),
        &r,
        Class::Keyboard,
        grab(false),
        Reason::Keyboard,
    );
}

#[test]
fn cabbie_outputs_are_never_grabbed_whatever_the_rules_say() {
    let r = rules("[devices]\ninclude = [\"cabbie keyboard\", \"cabbie pointer\"]\n");
    for f in [
        cabbie_keyboard("cabbie keyboard"),
        cabbie_pointer("cabbie pointer"),
    ] {
        check(&f, &r, Class::Virtual, Handling::Leave, Reason::OwnOutput);
    }
    // Even if one showed up as a physical device.
    let mut f = cabbie_keyboard("cabbie keyboard");
    f.bus = 0x03;
    f.devpath = "/devices/pci0000:00/usb1/input/input30".into();
    check(
        &f,
        &no_rules(),
        Class::Virtual,
        Handling::Leave,
        Reason::OwnOutput,
    );
}

#[test]
fn exclude_wins_over_include() {
    let r = rules(
        "[devices]\ninclude = [\"RustDesk UInput Keyboard\"]\nexclude = [{ path = \"/dev/input/event20\" }]\n",
    );
    let rule = DeviceMatch::Path("/dev/input/event20".into());
    check(
        &rustdesk(),
        &r,
        Class::Ignored,
        Handling::Leave,
        Reason::Excluded(rule),
    );
}

#[test]
fn exclude_rules_by_every_kind() {
    let kb = magic_keyboard();
    for (toml, rule) in [
        (
            "\"Apple Inc. Magic Keyboard\"",
            DeviceMatch::Name(kb.name.clone()),
        ),
        (
            "{ path = \"/dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-event-kbd\" }",
            DeviceMatch::Path(kb.by_id[0].clone()),
        ),
        (
            "{ path = \"/dev/input/event4\" }",
            DeviceMatch::Path(kb.node.clone()),
        ),
        (
            "{ uniq = \"F0B3EC0AA1B2\" }",
            DeviceMatch::Uniq(kb.uniq.clone()),
        ),
    ] {
        let r = rules(&format!("[devices]\nexclude = [{toml}]\n"));
        check(
            &kb,
            &r,
            Class::Ignored,
            Handling::Leave,
            Reason::Excluded(rule),
        );
    }
    let id = crate::rules::synthetic_id_with_phys(&kb);
    let r = rules(&format!("[devices]\nexclude = [{{ id = \"{id}\" }}]\n"));
    check(
        &kb,
        &r,
        Class::Ignored,
        Handling::Leave,
        Reason::Excluded(DeviceMatch::Id(id)),
    );
}

#[test]
fn excluding_a_pointer_stops_watching_it() {
    let r = rules("[devices]\nexclude = [\"Logitech USB Optical Mouse\"]\n");
    let got = classify(&mouse(), &r, &Mode::Normal);
    assert_eq!(got.handling, Handling::Leave);
    assert_eq!(got.class, Class::Ignored);
}

#[test]
fn rules_that_name_other_devices_change_nothing() {
    let r = rules("[devices]\nexclude = [\"Other\"]\ninclude = [{ uniq = \"zz\" }]\n");
    check(
        &magic_keyboard(),
        &r,
        Class::Keyboard,
        grab(false),
        Reason::Keyboard,
    );
    check(
        &rustdesk(),
        &r,
        Class::Virtual,
        Handling::Leave,
        Reason::Virtual { bus: false },
    );
}
