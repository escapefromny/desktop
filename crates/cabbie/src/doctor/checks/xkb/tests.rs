use super::*;
use crate::doctor::fake::{Fake, exit, ok};
use crate::doctor::report::Status;

const GET: &str = "gsettings get org.gnome.desktop.input-sources xkb-options";

fn gnome(value: &str) -> Fake {
    Fake::new().cmd(GET, ok(value))
}

#[test]
fn classifies_options() {
    for bad in [
        "altwin:swap_alt_win",
        "ctrl:nocaps",
        "ctrl:swapcaps",
        "caps:escape",
        "caps:super",
        "shift:both_capslock",
        "lv3:ralt_switch",
        "lv5:rwin_switch_lock",
        "compose:ralt",
        "compose:rwin-altgr",
        "compose:caps",
    ] {
        assert!(reassigns_modifier(bad), "{bad}");
    }
    for fine in [
        "compose:menu",
        "compose:prsc",
        "terminate:ctrl_alt_bksp",
        "grp_led:scroll",
        "numpad:mac",
        "eurosign:e",
        "custom",
        "",
        "ctrlx:y",
    ] {
        assert!(!reassigns_modifier(fine), "{fine}");
    }
}

#[test]
fn empty_gnome_options_pass() {
    let f = check(&gnome("@as []\n"));
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert_eq!(f.reason, "no modifier-reassigning options (none set)");
}

#[test]
fn harmless_gnome_options_pass_and_are_named() {
    let f = check(&gnome("['terminate:ctrl_alt_bksp', 'compose:menu']"));
    assert_eq!(f.status, Status::Pass);
    assert!(
        f.reason
            .contains("terminate:ctrl_alt_bksp, compose:menu only")
    );
}

#[test]
fn modifier_options_in_gnome_fail_and_are_listed() {
    let f = check(&gnome(
        "['ctrl:nocaps', 'compose:menu', 'altwin:swap_lalt_lwin']",
    ));
    assert_eq!(f.status, Status::Fail);
    assert_eq!(
        f.reason,
        "GNOME sets ctrl:nocaps, altwin:swap_lalt_lwin, which reassigns modifiers cabbie remaps"
    );
    assert!(f.fix.unwrap().contains("xkb-options"));
}

#[test]
fn unreadable_or_garbled_gnome_options_warn() {
    assert_eq!(check(&Fake::new()).status, Status::Warn);
    let f = check(&Fake::new().cmd(GET, exit(1, "", "No such schema")));
    assert_eq!(f.status, Status::Warn);
    assert!(f.reason.ends_with("No such schema"));
    assert_eq!(check(&gnome("'x'")).status, Status::Warn);
}

#[test]
fn system_defaults_warn() {
    let sys = gnome("@as []").file(
        "/etc/default/keyboard",
        "XKBMODEL=\"pc105\"\nXKBOPTIONS=\"caps:escape,compose:menu\"\n",
    );
    let f = check(&sys);
    assert_eq!(f.status, Status::Warn);
    assert_eq!(
        f.reason,
        "/etc/default/keyboard sets caps:escape; the login screen and new sessions inherit it"
    );

    let xorg = "Section \"InputClass\"\n  Option \"XkbLayout\" \"us\"\n  Option \"XkbOptions\" \"altwin:swap_alt_win\"\nEndSection\n";
    let f = check(&gnome("@as []").file("/etc/X11/xorg.conf.d/00-keyboard.conf", xorg));
    assert_eq!(f.status, Status::Warn);
    assert!(
        f.reason
            .starts_with("/etc/X11/xorg.conf.d/00-keyboard.conf sets altwin:swap_alt_win")
    );
}

#[test]
fn gnome_failures_take_precedence_over_system_warnings() {
    let sys =
        gnome("['ctrl:nocaps']").file("/etc/default/keyboard", "XKBOPTIONS=\"caps:escape\"\n");
    assert_eq!(check(&sys).status, Status::Fail);
}

#[test]
fn clean_system_defaults_pass() {
    let sys = gnome("@as []").file(
        "/etc/default/keyboard",
        "XKBLAYOUT=\"us\"\nXKBOPTIONS=\"\"\n",
    );
    assert_eq!(check(&sys).status, Status::Pass);
}

#[test]
fn parses_default_keyboard() {
    assert_eq!(
        parse_default_keyboard("XKBOPTIONS=\"a, b,,c\"\n"),
        ["a", "b", "c"]
    );
    assert_eq!(
        parse_default_keyboard("XKBOPTIONS='a'\nXKBOPTIONS=b\n"),
        ["b"]
    );
    assert_eq!(
        parse_default_keyboard("XKBOPTIONS=\"\"\n"),
        Vec::<String>::new()
    );
    assert_eq!(parse_default_keyboard(""), Vec::<String>::new());
    assert_eq!(
        parse_default_keyboard("# XKBOPTIONS=\"ctrl:nocaps\""),
        Vec::<String>::new()
    );
}

#[test]
fn parses_xorg() {
    let text = "Option \"XkbOptions\" \"a,b\"\n Option \"xkboptions\" \"c\"\n#Option \"XkbOptions\" \"d\"\nOption \"XkbLayout\" \"us\"\nOption \"XkbOptions\"\n";
    assert_eq!(parse_xorg(text), ["a", "b", "c"]);
}
