use super::*;

fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| {
        vars.iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| (*v).to_owned())
    }
}

#[test]
fn inventory_desktop_samples() {
    assert_eq!(normalize_desktop("ubuntu:GNOME"), "gnome");
    assert_eq!(normalize_desktop("KDE"), "kde");
    assert_eq!(normalize_desktop("X-Cinnamon"), "cinnamon");
    assert_eq!(normalize_desktop("Unity:Unity7"), "unity");
}

#[test]
fn every_desktop_name() {
    let cases = [
        ("AnduinOS", "gnome"),
        ("GNOME", "gnome"),
        ("GNOME-Classic:GNOME", "gnome"),
        ("Zorin:GNOME", "gnome"),
        ("Budgie:GNOME", "budgie"),
        ("COSMIC", "cosmic"),
        ("DDE", "dde"),
        ("Deepin", "deepin"),
        ("Enlightenment", "enlightenment"),
        ("Hyprland", "hyprland"),
        ("ICEWM", "icewm"),
        ("Plasma", "kde"),
        ("MATE", "mate"),
        ("miracle-wm", "miracle-wm"),
        ("nebide", "nebide"),
        ("Pantheon", "pantheon"),
        ("pop:GNOME", "pop"),
        ("sway", "sway"),
        ("default", "trinity"),
        ("Trinity", "trinity"),
        ("XFCE", "xfce"),
        ("ubuntu-unity", "unity"),
    ];
    for (value, want) in cases {
        assert_eq!(normalize_desktop(value), want, "{value}");
    }
}

#[test]
fn unknown_and_empty_desktops() {
    assert_eq!(normalize_desktop("LXQt"), "lxqt");
    assert_eq!(normalize_desktop(" Wayfire "), "wayfire");
    assert_eq!(normalize_desktop(""), "");
    assert_eq!(
        normalize_desktop(":GNOME"),
        "",
        "only the first entry counts"
    );
}

#[test]
fn desktop_falls_back_through_the_session_variables() {
    let all = [
        ("XDG_CURRENT_DESKTOP", "ubuntu:GNOME"),
        ("XDG_SESSION_DESKTOP", "KDE"),
        ("DESKTOP_SESSION", "xfce"),
    ];
    assert_eq!(desktop_from_env(env(&all)), "gnome");
    let empty_current = [
        ("XDG_CURRENT_DESKTOP", ""),
        ("XDG_SESSION_DESKTOP", "KDE"),
        ("DESKTOP_SESSION", "xfce"),
    ];
    assert_eq!(desktop_from_env(env(&empty_current)), "kde");
    let blank = [("XDG_CURRENT_DESKTOP", "  "), ("DESKTOP_SESSION", "xfce")];
    assert_eq!(desktop_from_env(env(&blank)), "xfce");
    assert_eq!(
        desktop_from_env(env(&[("DESKTOP_SESSION", "mate")])),
        "mate"
    );
    assert_eq!(desktop_from_env(env(&[])), "");
    assert_eq!(DESKTOP_VARS[0], "XDG_CURRENT_DESKTOP");
}

#[test]
fn distro_normalization() {
    let cases = [
        ("linuxmint", "mint"),
        ("pop", "pop"),
        ("debian", "debian"),
        ("Debian GNU/Linux", "debian"),
        ("fedora-asahi-remix", "fedora"),
        ("kdeneon", "neon"),
        ("KDE neon", "neon"),
        ("Linux Mint", "mint"),
        ("manjaro", "manjaro"),
        ("Red Hat Enterprise Linux", "rhel"),
        ("rhel", "rhel"),
        ("rocky", "rocky"),
        ("Rocky Linux", "rocky"),
        ("ubuntu", "ubuntu"),
        ("zorin", "zorin"),
        ("almalinux", "almalinux"),
        ("ubuntu-core", "ubuntu-core"),
        ("manjaro-arm", "manjaro-arm"),
        ("kde", "kde"),
        ("redhat", "rhel"),
        ("red", "red"),
    ];
    for (id, want) in cases {
        assert_eq!(normalize_distro(id), want, "{id}");
    }
}

#[test]
fn distro_from_os_release_and_lsb_release() {
    let os = "NAME=\"Ubuntu\"\nVERSION_ID=\"26.04\"\nID=ubuntu\nID_LIKE=debian\n";
    assert_eq!(distro_from_release(Some(os), None), "ubuntu");
    assert_eq!(distro_from_release(Some("ID=linuxmint\n"), None), "mint");
    assert_eq!(distro_from_release(Some("ID='pop'\n"), None), "pop");
    assert_eq!(
        distro_from_release(Some("ID=\"\"\nNAME=\"Fedora Linux\"\n"), None),
        "fedora",
        "an empty ID falls back to NAME"
    );
    assert_eq!(
        distro_from_release(Some("PRETTY_NAME=\"Rocky Linux 9\"\n"), None),
        "rocky"
    );
    assert_eq!(
        distro_from_release(Some("VERSION=1\n"), Some("DISTRIB_ID=Ubuntu\n")),
        "ubuntu"
    );
    assert_eq!(
        distro_from_release(None, Some("DISTRIB_ID=\"ManjaroLinux\"")),
        "manjarolinux"
    );
    assert_eq!(distro_from_release(None, None), "");
    assert_eq!(distro_from_release(Some("garbage\n=\n"), Some("")), "");
    assert_eq!(
        distro_from_release(Some("  ID = debian  \nIDX=fedora\n"), None),
        "debian"
    );
}

#[test]
fn desktop_versions() {
    assert_eq!(
        desktop_version("gnome", Some("GNOME Shell 49.1\n"), None),
        Some(49)
    );
    assert_eq!(
        desktop_version("gnome", Some("GNOME Shell 3.38.4"), None),
        Some(3)
    );
    assert_eq!(desktop_version("gnome", Some("GNOME Shell"), None), None);
    assert_eq!(desktop_version("gnome", None, Some("6")), None);
    assert_eq!(desktop_version("kde", None, Some("6")), Some(6));
    assert_eq!(
        desktop_version("kde", Some("GNOME Shell 49"), Some("")),
        None
    );
    assert_eq!(
        desktop_version("xfce", Some("GNOME Shell 49"), Some("5")),
        None
    );
    assert_eq!(
        desktop_version("gnome", Some("GNOME Shell 99999999999"), None),
        None,
        "out of range"
    );
}
