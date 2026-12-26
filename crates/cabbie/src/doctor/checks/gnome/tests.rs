use super::*;
use crate::doctor::fake::{Fake, exit, ok};
use crate::doctor::report::Status;

const OVERLAY: &str = "gsettings get org.gnome.mutter overlay-key";
const TOGGLE: &str = "gsettings get org.gnome.shell.keybindings toggle-overview";
const INFO: &str = "gnome-extensions info snake@escapefromny";

fn info(enabled: &str, state: &str) -> String {
    format!(
        "snake@escapefromny\n  Name: Escape from New York\n  Description: x\nState: in a description line\n  \
         Path: /p\n  Enabled: {enabled}\n  State: {state}\n"
    )
}

#[test]
fn overlay_key_empty_passes() {
    let f = overlay_key(&Fake::new().cmd(OVERLAY, ok("''\n")));
    assert_eq!(f.status, Status::Pass, "{f:?}");
}

#[test]
fn overlay_key_set_fails() {
    let f = overlay_key(&Fake::new().cmd(OVERLAY, ok("'Super_L'\n")));
    assert_eq!(f.status, Status::Fail);
    assert!(f.reason.contains("'Super_L'"));
    assert!(
        f.fix
            .unwrap()
            .contains("`sh install/install.sh install --with-keys`")
    );
}

#[test]
fn overlay_key_unreadable_or_garbled_warns() {
    let f =
        overlay_key(&Fake::new().cmd(OVERLAY, exit(1, "", "No such schema “org.gnome.mutter”")));
    assert_eq!(f.status, Status::Warn);
    assert!(f.reason.contains("No such schema"));
    assert_eq!(overlay_key(&Fake::new()).status, Status::Warn);
    assert_eq!(
        overlay_key(&Fake::new().cmd(OVERLAY, ok("nonsense"))).status,
        Status::Warn
    );
}

#[test]
fn toggle_overview_spec_value_passes() {
    let f = toggle_overview(&Fake::new().cmd(TOGGLE, ok("['<Shift><Control>space']\n")));
    assert_eq!(f.status, Status::Pass, "{f:?}");
}

#[test]
fn toggle_overview_equivalent_spellings_pass() {
    for v in [
        "['<Control><Shift>space']",
        "['<Primary><Shift>space']",
        "['<shift><ctrl>Space']",
        "['<Super>s', '<Shift><Control>space']",
    ] {
        let f = toggle_overview(&Fake::new().cmd(TOGGLE, ok(v)));
        assert_eq!(f.status, Status::Pass, "{v}");
    }
}

#[test]
fn toggle_overview_other_values_fail() {
    for v in [
        "['<Super>s']",
        "@as []",
        "['<Control>space']",
        "['<Shift><Control><Alt>space']",
    ] {
        let f = toggle_overview(&Fake::new().cmd(TOGGLE, ok(v)));
        assert_eq!(f.status, Status::Fail, "{v}");
        assert!(f.reason.contains("Cmd-Space"));
    }
}

#[test]
fn toggle_overview_unreadable_warns() {
    assert_eq!(toggle_overview(&Fake::new()).status, Status::Warn);
    let f = toggle_overview(&Fake::new().cmd(TOGGLE, ok("'x'")));
    assert_eq!(f.status, Status::Warn);
    assert!(f.reason.contains("cannot parse"));
}

#[test]
fn normalizes_accelerators() {
    let want = Some((
        vec!["control".to_owned(), "shift".to_owned()],
        "space".to_owned(),
    ));
    assert_eq!(normalize("<Shift><Control>space"), want);
    assert_eq!(normalize(" <Ctrl><Shift><Shift>SPACE "), want);
    assert_eq!(normalize("<Shift>"), None);
    assert_eq!(normalize("<Shift"), None);
    assert_eq!(normalize("space"), Some((vec![], "space".to_owned())));
}

#[test]
fn parses_extension_info() {
    assert_eq!(
        parse_info(&info("Yes", "ACTIVE")),
        (Some(true), Some("ACTIVE".into()))
    );
    assert_eq!(
        parse_info(&info("No", "INACTIVE")),
        (Some(false), Some("INACTIVE".into()))
    );
    assert_eq!(parse_info("nothing"), (None, None));
}

#[test]
fn extension_active_passes() {
    let f = extension(&Fake::new().cmd(INFO, ok(&info("Yes", "ACTIVE"))));
    assert_eq!(f.status, Status::Pass, "{f:?}");
}

#[test]
fn extension_disabled_fails_with_the_enable_command() {
    let f = extension(&Fake::new().cmd(INFO, ok(&info("No", "INACTIVE"))));
    assert_eq!(f.status, Status::Fail);
    assert_eq!(
        f.fix.as_deref(),
        Some("`gnome-extensions enable snake@escapefromny`")
    );
}

#[test]
fn extension_enabled_but_broken_fails() {
    for state in ["ERROR", "OUT OF DATE", "INACTIVE"] {
        let f = extension(&Fake::new().cmd(INFO, ok(&info("Yes", state))));
        assert_eq!(f.status, Status::Fail, "{state}");
        assert!(f.reason.ends_with(state));
    }
}

#[test]
fn extension_missing_fails() {
    let f = extension(&Fake::new().cmd(
        INFO,
        exit(2, "", "Extension “snake@escapefromny” doesn't exist\n"),
    ));
    assert_eq!(f.status, Status::Fail);
    assert!(f.reason.contains("not installed"));
}

#[test]
fn extension_query_problems_warn() {
    assert_eq!(extension(&Fake::new()).status, Status::Warn);
    let f = extension(&Fake::new().cmd(INFO, exit(1, "", "Could not connect to GNOME Shell")));
    assert_eq!(f.status, Status::Warn);
    assert!(f.reason.contains("Could not connect"));
    let f = extension(&Fake::new().cmd(INFO, ok("garbage\n")));
    assert_eq!(f.status, Status::Warn);
}
