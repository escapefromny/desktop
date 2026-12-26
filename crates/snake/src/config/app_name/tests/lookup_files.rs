//! Which desktop file names the app: GLib's directory order, Hidden and
//! refused files, the subdirectory prefix rule and the shell's window class
//! heuristics.

use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{name_env, put};
use crate::config::app_name::desktop::{candidate_ids, load, Entry};
use crate::config::app_name::{app_name_in, app_name_of_file};
use crate::config::curated::MenuDirs;

fn entry(name: &str, extra: &str) -> String {
    format!("[Desktop Entry]\nType=Application\nName={name}\n{extra}")
}

/// Data directories `user` and `sys` under one temp root.
struct Dirs {
    root: TempDir,
}

impl Dirs {
    fn new() -> Self {
        Dirs {
            root: TempDir::new().unwrap(),
        }
    }
    fn data(&self) -> [PathBuf; 2] {
        [self.root.path().join("user"), self.root.path().join("sys")]
    }
    fn put(&self, which: usize, rel: &str, text: &str) {
        put(
            &self.data()[which],
            &format!("applications/{rel}"),
            text.as_bytes(),
        );
    }
    fn name(&self, app_id: &str) -> String {
        app_name_in(
            app_id,
            &MenuDirs::default(),
            &name_env(&self.data(), &[], &[]),
        )
    }
}

#[test]
fn the_user_directory_comes_first() {
    let d = Dirs::new();
    d.put(0, "org.example.App.desktop", &entry("User", ""));
    d.put(1, "org.example.App.desktop", &entry("System", ""));
    d.put(1, "org.example.Sys.desktop", &entry("Only System", ""));
    assert_eq!(d.name("org.example.App"), "User");
    assert_eq!(d.name("org.example.Sys"), "Only System");
}

#[test]
fn hidden_counts_as_no_app_and_masks_lower_directories() {
    let d = Dirs::new();
    d.put(
        0,
        "org.example.App.desktop",
        &entry("User", "Hidden=true\n"),
    );
    d.put(1, "org.example.App.desktop", &entry("System", ""));
    d.put(1, "org.example.Gone.desktop", &entry("Gone", "Hidden=1\n"));
    d.put(
        1,
        "org.example.Kept.desktop",
        &entry("Kept", "Hidden=false\nNoDisplay=true\n"),
    );
    assert_eq!(d.name("org.example.App"), "App");
    assert_eq!(
        d.name("org.example.Gone"),
        "Gone",
        "from the id, not the file"
    );
    assert_eq!(d.name("org.example.Kept"), "Kept");
}

#[test]
fn a_file_glib_refuses_lets_the_next_directory_decide() {
    let d = Dirs::new();
    for (id, text) in [
        (
            "Link",
            "[Desktop Entry]\nType=Link\nName=Link\n".to_string(),
        ),
        ("Notype", "[Desktop Entry]\nName=No Type\n".into()),
        (
            "Spacetype",
            "[Desktop Entry]\nType=Application \nName=Spaced\n".into(),
        ),
        (
            "Group",
            "[Other]\nk=v\n[Desktop Entry]\nType=Application\nName=Second Group\n".into(),
        ),
        ("Junk", entry("Junk", "not a key\n")),
        ("Empty", String::new()),
    ] {
        d.put(0, &format!("org.example.{id}.desktop"), &text);
        d.put(
            1,
            &format!("org.example.{id}.desktop"),
            &entry("From System", ""),
        );
        assert_eq!(d.name(&format!("org.example.{id}")), "From System", "{id}");
    }
    d.put(
        0,
        "org.example.Only.desktop",
        "[Desktop Entry]\nType=Link\nName=Link\n",
    );
    assert_eq!(d.name("org.example.Only"), "Only");
    // A directory named like a desktop file is no file.
    std::fs::create_dir_all(d.data()[0].join("applications/org.example.Dir.desktop")).unwrap();
    d.put(1, "org.example.Dir.desktop", &entry("Dir System", ""));
    assert_eq!(d.name("org.example.Dir"), "Dir System");
}

#[test]
fn a_dash_in_the_id_can_be_a_subdirectory() {
    let d = Dirs::new();
    d.put(1, "kde/konsole.desktop", &entry("Konsole", ""));
    d.put(1, "a/b/c-d.desktop", &entry("Deep", ""));
    d.put(1, "x-y/z.desktop", &entry("Dashed Dir", ""));
    d.put(0, "m/n.desktop", &entry("User Nested", ""));
    d.put(1, "m-n.desktop", &entry("System Flat", ""));
    d.put(1, "p-q.desktop", &entry("Flat", ""));
    d.put(1, "p/q.desktop", &entry("Nested", ""));
    assert_eq!(d.name("kde-konsole"), "Konsole");
    assert_eq!(d.name("a-b-c-d"), "Deep");
    assert_eq!(d.name("x-y-z"), "Dashed Dir");
    assert_eq!(
        d.name("m-n"),
        "User Nested",
        "directory order beats the form of the match"
    );
    assert_eq!(
        d.name("p-q"),
        "Flat",
        "the file itself first in one directory"
    );
}

#[test]
fn ids_cannot_leave_the_applications_directory() {
    let d = Dirs::new();
    d.put(1, "inner.desktop", &entry("Inner", ""));
    put(
        &d.data()[1],
        "outside.desktop",
        entry("Outside", "").as_bytes(),
    );
    std::fs::create_dir_all(d.data()[1].join("applications/sub")).unwrap();
    for id in [
        "..-outside",
        "sub-..-..-outside",
        "-inner",
        ".-inner",
        "sub/../inner",
        "inner\0",
    ] {
        assert_eq!(d.name(id), crate::model::normalize_app_name(id), "{id:?}");
    }
}

#[test]
fn window_classes_are_matched_as_the_shell_does() {
    let d = Dirs::new();
    d.put(1, "google-chrome.desktop", &entry("Google Chrome", ""));
    d.put(1, "gnome-calculator.desktop", &entry("Calculator", ""));
    d.put(1, "fedora-eclipse.desktop", &entry("Eclipse", ""));
    d.put(1, "Exact.desktop", &entry("Exact Case", ""));
    d.put(1, "exact.desktop", &entry("Lower Case", ""));
    d.put(1, "hid.desktop", &entry("Hidden", "Hidden=true\n"));
    d.put(1, "gnome-hid.desktop", &entry("Prefixed", ""));
    assert_eq!(d.name("Google-chrome"), "Google Chrome");
    assert_eq!(d.name("calculator"), "Calculator");
    assert_eq!(d.name("Fedora Eclipse"), "Eclipse");
    assert_eq!(d.name("Exact"), "Exact Case");
    assert_eq!(d.name("EXACT"), "Lower Case");
    assert_eq!(
        d.name("hid"),
        "Prefixed",
        "a hidden id goes on to the prefixed ones"
    );
    assert_eq!(
        candidate_ids("Ab C")[..2],
        ["Ab C".to_string(), "gnome-Ab C".into()]
    );
    assert_eq!(candidate_ids("Ab C")[5], "ab-c");
    assert_eq!(candidate_ids("abc").len(), 5, "no lowercase repeat");
}

#[test]
fn load_reports_what_glib_makes_of_a_file() {
    let d = Dirs::new();
    let env = name_env(&d.data(), &[], &[]);
    let file = |text: &str| {
        let p = d.root.path().join("f.desktop");
        std::fs::write(&p, text).unwrap();
        load(&p, &env)
    };
    assert_eq!(file(&entry("A", "")), Entry::App(Some("A".into())));
    assert_eq!(file(&entry("A", "Hidden=true\n")), Entry::Hidden);
    assert_eq!(
        file("[Desktop Entry]\nType=Application\n"),
        Entry::App(None)
    );
    assert_eq!(
        file("[Desktop Entry]\nType=Directory\nName=D\n"),
        Entry::Refused
    );
    assert_eq!(
        load(Path::new("/nonexistent/x.desktop"), &env),
        Entry::Refused
    );
}

#[test]
fn the_dump_names_its_file_by_the_same_rules() {
    let d = Dirs::new();
    let env = name_env(&d.data(), &[("LANG", "de")], &[]);
    let p = d.root.path().join("loose.desktop");
    let none = MenuDirs::default();
    std::fs::write(&p, entry("Loose", "Name[de]=Lose\n")).unwrap();
    assert_eq!(
        app_name_of_file("org.example.Loose", &p, &none, &env),
        "Lose"
    );
    std::fs::write(&p, entry("Loose", "Hidden=true\n")).unwrap();
    assert_eq!(
        app_name_of_file("org.example.Loose", &p, &none, &env),
        "Loose"
    );
    let menus = d.root.path().join("menus");
    put(
        &menus,
        "names.json",
        br#"{"org.example.Loose": "Override"}"#,
    );
    let dirs = MenuDirs {
        user: Some(menus),
        shipped: None,
    };
    assert_eq!(
        app_name_of_file("org.example.Loose", &p, &dirs, &env),
        "Override"
    );
}
