use crate::harvest::desktop::{application_dirs, find, find_in_dir, parse, unescape_value};
use std::path::{Path, PathBuf};

#[test]
fn parses_only_the_desktop_entry_group() {
    let text = "# comment\n[Desktop Entry]\nName=Text Editor\nName[de]=Texteditor\n  Exec = gnome-text-editor %U \n\
        TryExec=gnome-text-editor\nX-Flatpak=org.x.Y\nExec=second-exec-ignored\n\n[Desktop Action new-window]\nExec=other --new\nName=New\n";
    let e = parse(text, Path::new("/a/applications/org.gnome.TextEditor.desktop"));
    assert_eq!(e.id, "org.gnome.TextEditor");
    assert_eq!(e.name.as_deref(), Some("Text Editor"));
    assert_eq!(e.exec.as_deref(), Some("gnome-text-editor %U"));
    assert_eq!(e.try_exec.as_deref(), Some("gnome-text-editor"));
    assert_eq!(e.flatpak.as_deref(), Some("org.x.Y"));
}

#[test]
fn keys_before_the_group_or_in_other_groups_are_ignored() {
    let e = parse("Exec=before\n[Desktop Action a]\nExec=action\n[Other]\nExec=x\nnot a key line\n", Path::new("/x/a.desktop"));
    assert_eq!(e.exec, None);
    assert_eq!(e.name, None);
    let empty = parse("", Path::new("/x/b.desktop"));
    assert_eq!((empty.id.as_str(), empty.exec), ("b", None));
}

#[test]
fn value_escapes() {
    assert_eq!(unescape_value(r"a\sb\tc\nd\re\\f"), "a b\tc\nd\re\\f");
    assert_eq!(unescape_value(r#"keep \" for exec"#), r#"keep \" for exec"#);
    assert_eq!(unescape_value("trailing\\"), "trailing\\");
}

fn tree() -> (tempfile::TempDir, Vec<PathBuf>) {
    let dir = tempfile::tempdir().unwrap();
    let user = dir.path().join("user/applications");
    let sys = dir.path().join("sys/applications");
    for d in [&user, &sys] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(user.join("org.example.Both.desktop"), "[Desktop Entry]\nExec=user\n").unwrap();
    std::fs::write(sys.join("org.example.Both.desktop"), "[Desktop Entry]\nExec=sys\n").unwrap();
    std::fs::write(sys.join("org.example.Sys.desktop"), "").unwrap();
    std::fs::create_dir_all(sys.join("kde")).unwrap();
    std::fs::write(sys.join("kde/konsole.desktop"), "").unwrap();
    std::fs::write(sys.join("Org.Example.Mixed.desktop"), "").unwrap();
    std::fs::create_dir_all(sys.join("org.example.Dir.desktop")).unwrap();
    let dirs = application_dirs(&[dir.path().join("user"), dir.path().join("sys")]);
    (dir, dirs)
}

#[test]
fn finds_by_id_user_first_then_nested_then_case_insensitive() {
    let (dir, dirs) = tree();
    let user = dir.path().join("user/applications");
    let sys = dir.path().join("sys/applications");
    assert_eq!(find("org.example.Both", &dirs), Some(user.join("org.example.Both.desktop")));
    assert_eq!(find("org.example.Both.desktop", &dirs), Some(user.join("org.example.Both.desktop")));
    assert_eq!(find("org.example.Sys", &dirs), Some(sys.join("org.example.Sys.desktop")));
    assert_eq!(find("kde-konsole", &dirs), Some(sys.join("kde/konsole.desktop")));
    assert_eq!(find("org.example.mixed", &dirs), Some(sys.join("Org.Example.Mixed.desktop")));
    assert_eq!(find("org.example.Dir", &dirs), None, "a directory is not a desktop file");
    assert_eq!(find("org.example.Missing", &dirs), None);
    assert_eq!(find("", &dirs), None);
    assert_eq!(find("org.example.Sys", &[]), None);
}

#[test]
fn finds_by_path() {
    let (dir, dirs) = tree();
    let p = dir.path().join("sys/applications/org.example.Sys.desktop");
    assert_eq!(find(p.to_str().unwrap(), &[]), Some(p.clone()));
    let missing = dir.path().join("nope.desktop");
    assert_eq!(find(missing.to_str().unwrap(), &dirs), None);
    assert_eq!(find("relative/dir/x.desktop", &dirs), None);
}

#[test]
fn nested_ids_match_at_any_depth_and_stay_inside() {
    let dir = tempfile::tempdir().unwrap();
    let apps = dir.path().join("applications");
    for rel in [
        "a/b/c-d.desktop",
        "x-y/z.desktop",
        "p-q.desktop",
        "p/q.desktop",
    ] {
        std::fs::create_dir_all(apps.join(rel).parent().unwrap()).unwrap();
        std::fs::write(apps.join(rel), "").unwrap();
    }
    std::fs::write(dir.path().join("outside.desktop"), "").unwrap();
    let dirs = [apps.clone()];
    assert_eq!(find("a-b-c-d", &dirs), Some(apps.join("a/b/c-d.desktop")));
    assert_eq!(find("x-y-z", &dirs), Some(apps.join("x-y/z.desktop")));
    assert_eq!(
        find("p-q", &dirs),
        Some(apps.join("p-q.desktop")),
        "the file itself first"
    );
    assert_eq!(find_in_dir(&apps, "..-outside"), None);
    assert_eq!(find_in_dir(&apps, "a-..-p-q"), None);
    assert_eq!(find_in_dir(&apps, "-p-q"), None);
    assert_eq!(find_in_dir(&apps, ""), None);
}
