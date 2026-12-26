//! The name's order (names.json, the desktop Name, the app id) and its
//! localization.

use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{mo_bytes, name_env, put};
use crate::config::app_name::app_name_in;
use crate::config::curated::MenuDirs;

/// A data directory with `applications/` files, menu dirs, catalogs.
struct Fixture {
    root: TempDir,
}

impl Fixture {
    fn new() -> Self {
        Fixture {
            root: TempDir::new().unwrap(),
        }
    }
    fn data(&self) -> PathBuf {
        self.root.path().join("share")
    }
    fn app(&self, file: &str, text: &str) {
        put(
            &self.data(),
            &format!("applications/{file}"),
            text.as_bytes(),
        );
    }
    fn menus(&self, which: &str, names: &str) -> PathBuf {
        let dir = self.root.path().join(which);
        put(&dir, "names.json", names.as_bytes());
        dir
    }
    fn locale(&self) -> PathBuf {
        self.root.path().join("locale")
    }
    fn name(&self, app_id: &str, dirs: &MenuDirs, locale: &[(&str, &str)]) -> String {
        app_name_in(
            app_id,
            dirs,
            &name_env(&[self.data()], locale, &[self.locale()]),
        )
    }
}

const FILES: &str =
    "[Desktop Entry]\nType=Application\nName=Files\nName[de]=Dateien\nName[de_AT]=Dateien (AT)\n\
                     Name[sr@latin]=Datoteke\nName[sr_RS]=Датотеке\nName[C]=Files (C)\n";

#[test]
fn names_json_user_then_shipped_beats_the_desktop_name() {
    let f = Fixture::new();
    f.app(
        "org.example.Files.desktop",
        "[Desktop Entry]\nType=Application\nName=Files\n",
    );
    let user = f.menus("user", r#"{"org.example.Files": "Mine"}"#);
    let shipped = f.menus(
        "shipped",
        r#"{"org.example.files": "Shipped", "org.example.Other": "Other Shipped"}"#,
    );
    let both = MenuDirs {
        user: Some(user.clone()),
        shipped: Some(shipped.clone()),
    };
    assert_eq!(f.name("org.example.Files", &both, &[]), "Mine");
    let shipped_only = MenuDirs {
        user: Some(f.root.path().join("none")),
        shipped: Some(shipped),
    };
    assert_eq!(f.name("org.example.Files", &shipped_only, &[]), "Shipped");
    assert_eq!(
        f.name("org.example.Other", &both, &[]),
        "Other Shipped",
        "no desktop file needed"
    );
    assert_eq!(
        f.name("org.example.Files", &MenuDirs::default(), &[]),
        "Files"
    );
    let malformed = MenuDirs {
        user: Some(f.menus("bad", "{not json")),
        shipped: None,
    };
    assert_eq!(
        f.name("org.example.Files", &malformed, &[]),
        "Files",
        "a malformed names.json has no entry"
    );
}

#[test]
fn without_a_desktop_file_the_name_comes_from_the_id() {
    let f = Fixture::new();
    assert_eq!(
        f.name("org.gnome.Nautilus", &MenuDirs::default(), &[]),
        "Nautilus"
    );
    assert_eq!(f.name("warp", &MenuDirs::default(), &[]), "Warp");
}

#[test]
fn the_desktop_name_is_localized_as_glib_does() {
    let f = Fixture::new();
    f.app("org.example.Files.desktop", FILES);
    let name = |locale: &[(&str, &str)]| f.name("org.example.Files", &MenuDirs::default(), locale);
    assert_eq!(name(&[]), "Files (C)", "the C locale reads Name[C]");
    assert_eq!(
        name(&[("LANG", "en_US.UTF-8")]),
        "Files (C)",
        "C ends every list"
    );
    assert_eq!(name(&[("LANG", "de_DE.UTF-8")]), "Dateien");
    assert_eq!(name(&[("LANG", "de_AT.UTF-8")]), "Dateien (AT)");
    assert_eq!(
        name(&[("LANG", "de_AT.UTF-8"), ("LC_MESSAGES", "de_CH.UTF-8")]),
        "Dateien"
    );
    assert_eq!(
        name(&[("LANG", "de_AT.UTF-8"), ("LC_ALL", "fr_FR")]),
        "Files (C)"
    );
    assert_eq!(
        name(&[("LANG", "fr_FR"), ("LANGUAGE", "it:de_AT")]),
        "Dateien (AT)"
    );
    // GLib's order puts ll@mod before ll_CC.
    assert_eq!(name(&[("LANG", "sr_RS.UTF-8@latin")]), "Datoteke");
    assert_eq!(name(&[("LANG", "sr_RS.UTF-8")]), "Датотеке");
    let plain = Fixture::new();
    plain.app(
        "a.desktop",
        "[Desktop Entry]\nType=Application\nName=Plain\nName[de]=Schlicht\n",
    );
    assert_eq!(
        plain.name("a", &MenuDirs::default(), &[("LANG", "fr_FR")]),
        "Plain"
    );
}

#[test]
fn a_gettext_domain_translates_an_untranslated_name() {
    let f = Fixture::new();
    let catalog = mo_bytes(&[(b"Color", b"Colour"), (b"Files", b"Dateien")], false);
    put(&f.locale(), "en_GB/LC_MESSAGES/dom.mo", &catalog);
    put(
        &f.locale(),
        "en_GB/LC_MESSAGES/other.mo",
        &mo_bytes(&[(b"Color", b"Kolor")], false),
    );
    let ubuntu = "[Desktop Entry]\nType=Application\nName=Color\nX-Ubuntu-Gettext-Domain=dom\n";
    f.app("u.desktop", ubuntu);
    f.app("g.desktop", "[Desktop Entry]\nType=Application\nName=Color\nX-GNOME-Gettext-Domain=other\nX-Ubuntu-Gettext-Domain=dom\n");
    f.app("e.desktop", "[Desktop Entry]\nType=Application\nName=Color\nX-GNOME-Gettext-Domain=\nX-Ubuntu-Gettext-Domain=dom\n");
    f.app("t.desktop", "[Desktop Entry]\nType=Application\nName=Color\nName[fr]=Couleur\nX-Ubuntu-Gettext-Domain=dom\n");
    f.app(
        "x.desktop",
        "[Desktop Entry]\nType=Application\nName=Color\n[Other]\nX-Ubuntu-Gettext-Domain=dom\n",
    );
    f.app(
        "n.desktop",
        "[Desktop Entry]\nType=Application\nName=Unknown\nX-Ubuntu-Gettext-Domain=dom\n",
    );
    let none = MenuDirs::default();
    let gb = [("LANG", "en_GB.UTF-8")];
    assert_eq!(f.name("u", &none, &gb), "Colour");
    assert_eq!(
        f.name("g", &none, &gb),
        "Kolor",
        "X-GNOME-Gettext-Domain wins"
    );
    assert_eq!(
        f.name("e", &none, &gb),
        "Color",
        "an empty X-GNOME-Gettext-Domain still wins"
    );
    assert_eq!(
        f.name(
            "t",
            &none,
            &[("LANG", "en_GB.UTF-8"), ("LANGUAGE", "en_GB:fr")]
        ),
        "Couleur",
        "a Name[lang] for any language first"
    );
    assert_eq!(
        f.name("x", &none, &gb),
        "Color",
        "only [Desktop Entry]'s domain counts"
    );
    assert_eq!(f.name("n", &none, &gb), "Unknown", "no translation");
    assert_eq!(
        f.name(
            "u",
            &none,
            &[("LANG", "en_US.UTF-8"), ("LANGUAGE", "de:en_GB")]
        ),
        "Colour"
    );
    assert_eq!(
        f.name("u", &none, &[("LANG", "C"), ("LANGUAGE", "en_GB")]),
        "Color",
        "gettext ignores LANGUAGE under C"
    );
    assert_eq!(
        f.name("u", &none, &[("LANG", "fr_FR")]),
        "Color",
        "no catalog for the language"
    );
}

#[test]
fn an_empty_name_falls_back_to_the_id() {
    let f = Fixture::new();
    put(
        &f.locale(),
        "de/LC_MESSAGES/dom.mo",
        &mo_bytes(&[(b"", b"Project-Id-Version: x\n")], false),
    );
    f.app(
        "org.example.Blank.desktop",
        "[Desktop Entry]\nType=Application\nName=\nX-Ubuntu-Gettext-Domain=dom\n",
    );
    f.app(
        "org.example.Blankde.desktop",
        "[Desktop Entry]\nType=Application\nName=X\nName[de]=\n",
    );
    f.app(
        "org.example.Noname.desktop",
        "[Desktop Entry]\nType=Application\n",
    );
    f.app(
        "org.example.Badname.desktop",
        "[Desktop Entry]\nType=Application\nName=a\\q\n",
    );
    let de = [("LANG", "de_DE")];
    for id in [
        "org.example.Blank",
        "org.example.Blankde",
        "org.example.Noname",
        "org.example.Badname",
    ] {
        let want = id.rsplit('.').next().unwrap();
        assert_eq!(f.name(id, &MenuDirs::default(), &de), want, "{id}");
    }
}

/// The process environment: what focus uses (no test sets the locale or
/// data dirs of the test process, so only its shape is checked).
#[test]
fn the_process_environment_reads_the_standard_places() {
    let env = crate::config::app_name::NameEnv::process();
    assert!(env.app_dirs.iter().all(|d| d.ends_with("applications")));
    assert_eq!(env.languages.last().map(String::as_str), Some("C"));
    assert_eq!(
        env.locale_dirs,
        [
            Path::new("/usr/share/locale-langpack"),
            Path::new("/usr/share/locale")
        ]
    );
}
