use super::*;
use crate::doctor::fake::Fake;
use crate::doctor::report::Status;

/// The section the installer merges into the local overrides file.
const SHIPPED: &str = include_str!("../../../../../../install/cabbie.quirks");

fn section(text: &str) -> Section {
    ini::parse(text).remove(0)
}

#[test]
fn the_shipped_quirk_passes_from_the_local_file() {
    let f = check(&Fake::new().file(LOCAL, SHIPPED));
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert_eq!(
        f.reason,
        format!("[cabbie virtual keyboard] in {LOCAL} marks \"cabbie keyboard\" internal")
    );
}

#[test]
fn the_shipped_quirk_meets_the_spec() {
    let sections = ini::parse(SHIPPED);
    assert_eq!(sections.len(), 1);
    let s = &sections[0];
    assert_eq!(s.get("MatchName"), Some(OUTPUT_KEYBOARD));
    assert_eq!(s.get("MatchUdevType"), Some("keyboard"));
    assert_eq!(s.get(KEY), Some("internal"));
    assert!(selects_output_keyboard(s));
    // It must not reach the test-mode devices or other keyboards.
    for other in [
        "cabbie-test keyboard",
        "cabbie pointer",
        "AT Translated Set 2 keyboard",
    ] {
        assert!(!glob(s.get("MatchName").unwrap(), other), "{other}");
    }
}

#[test]
fn fails_without_a_quirk() {
    let f = check(&Fake::new());
    assert_eq!(f.status, Status::Fail);
    assert!(f.reason.contains("disable-while-typing"));
    assert!(f.fix.unwrap().contains(LOCAL));
}

#[test]
fn a_data_dir_file_counts() {
    let f = check(&Fake::new().file("/usr/share/libinput/90-cabbie.quirks", SHIPPED));
    assert_eq!(f.status, Status::Pass);
    assert!(f.reason.contains("/usr/share/libinput/90-cabbie.quirks"));
}

#[test]
fn the_local_file_overrides_the_data_dir() {
    let external = "[x]\nMatchName=cabbie*\nAttrKeyboardIntegration=external\n";
    let sys = Fake::new()
        .file("/usr/share/libinput/90-cabbie.quirks", SHIPPED)
        .file(LOCAL, external);
    let f = check(&sys);
    assert_eq!(f.status, Status::Fail);
    assert_eq!(
        f.reason,
        format!("[x] in {LOCAL} sets AttrKeyboardIntegration=external for \"cabbie keyboard\"")
    );

    let sys = Fake::new()
        .file("/usr/share/libinput/10-x.quirks", external)
        .file(LOCAL, SHIPPED);
    assert_eq!(check(&sys).status, Status::Pass);
}

#[test]
fn data_dir_files_apply_in_name_order() {
    let external = "[late]\nMatchName=*\nAttrKeyboardIntegration=external\n";
    let sys = Fake::new()
        .file("/usr/share/libinput/50-a.quirks", SHIPPED)
        .file("/usr/share/libinput/60-b.quirks", external)
        .file("/usr/share/libinput/README", external);
    assert_eq!(check(&sys).status, Status::Fail);
    let sys = Fake::new()
        .file("/usr/share/libinput/40-b.quirks", external)
        .file("/usr/share/libinput/50-a.quirks", SHIPPED);
    assert_eq!(check(&sys).status, Status::Pass);
}

#[test]
fn which_sections_select_the_output_keyboard() {
    let yes = [
        "[a]\nMatchName=cabbie keyboard\nAttrKeyboardIntegration=internal",
        "[a]\nMatchName=cabbie*\nAttrKeyboardIntegration=internal",
        "[a]\nMatchUdevType=keyboard\nAttrKeyboardIntegration=internal",
    ];
    for text in yes {
        assert!(selects_output_keyboard(&section(text)), "{text}");
    }
    let no = [
        "[a]\nAttrKeyboardIntegration=internal",
        "[a]\nMatchName=cabbie-test*\nAttrKeyboardIntegration=internal",
        "[a]\nMatchName=cabbie keyboard\nMatchUdevType=touchpad\nAttrKeyboardIntegration=internal",
        "[a]\nMatchName=cabbie keyboard\nMatchBus=usb\nAttrKeyboardIntegration=internal",
        "[a]\nMatchName=cabbie keyboard\nMatchDMIModalias=dmi:*\nAttrKeyboardIntegration=internal",
    ];
    for text in no {
        assert!(!selects_output_keyboard(&section(text)), "{text}");
    }
}

#[test]
fn sections_without_the_key_or_for_other_devices_are_ignored() {
    let local = format!(
        "{SHIPPED}\n[other]\nMatchName=Some Keyboard\nAttrKeyboardIntegration=external\n\
         [unrelated]\nMatchName=cabbie keyboard\nModelX=1\n"
    );
    assert_eq!(check(&Fake::new().file(LOCAL, &local)).status, Status::Pass);
}
