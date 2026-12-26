//! F4 (gtk4-inject-r2): `snake dump --placements`, the offline dry run of
//! where the frame puts untitled sections. Golden text for the Papers
//! fixture and for every outcome line; the cache and installed listings;
//! and a whole run over a fixture app that leaves every file as it was.

use std::path::{Path, PathBuf};

use super::untitled_papers::{papers, NAME};
use crate::harvest::tests::support;
use crate::harvest::HarvestEnv;
use crate::resolve::placements::{
    cached_apps, installed_ids, placements, render, render_app, run, AppReport, Found, Outcome,
};

const PAPERS: &str = "\
org.gnome.Papers \"Document Viewer\" [cache] /usr/bin/papers
  untitled menu 0: harvest /usr/bin/example [.gresource.app] /org/gnome/papers/ui/document-view.ui
    [Sign Digitally…] -> File (majority); votes: Sign Digitally…=File/verb
    [Continuous, Dual, Odd Pages Left, Right to Left Document] -> View (majority); votes: Continuous=View/verb, Dual=View/verb, Odd Pages Left=View/verb
    [Document Properties] -> File (majority); votes: Document Properties=File/verb
";

fn app(id: &str, outcome: Outcome) -> AppReport {
    AppReport {
        id: id.into(),
        name: "Name".into(),
        binary: "/usr/bin/x".into(),
        found: Found::Cache,
        outcome,
    }
}

#[test]
fn papers_golden() {
    let report = AppReport {
        id: "org.gnome.Papers".into(),
        name: NAME.into(),
        binary: "/usr/bin/papers".into(),
        found: Found::Cache,
        outcome: Outcome::Frame {
            placements: placements(NAME, &papers()),
            curated: false,
        },
    };
    assert_eq!(render_app(&report), PAPERS);
}

#[test]
fn every_outcome_has_its_one_line() {
    assert_eq!(
        render_app(&app("a", Outcome::NoMenus)),
        "a \"Name\" [cache] /usr/bin/x: no harvested menus\n"
    );
    assert_eq!(
        render_app(&app(
            "a",
            Outcome::Frame {
                placements: vec![],
                curated: false
            }
        )),
        "a \"Name\" [cache] /usr/bin/x: no untitled sections\n"
    );
    assert_eq!(
        render_app(&app(
            "a",
            Outcome::Frame {
                placements: vec![],
                curated: true
            }
        )),
        "a \"Name\" [cache] /usr/bin/x (a curated menu wins on the bar): no untitled sections\n"
    );
    let mut failed = app("a\nb", Outcome::Failed("bad\u{1b}[2K".into()));
    failed.binary = String::new();
    failed.found = Found::Installed;
    assert_eq!(
        render_app(&failed),
        "a\\nb \"Name\" [installed]: not harvested: bad\\u{1b}[2K\n"
    );
}

#[test]
fn the_header_counts_where_apps_came_from() {
    let reports = vec![
        app("a", Outcome::NoMenus),
        AppReport {
            found: Found::Installed,
            ..app("b", Outcome::NoMenus)
        },
    ];
    let text = render(&reports, true);
    assert!(text.starts_with("# snake dump --placements: "), "{text}");
    // RB2-2: the report says what rule 4 cannot see offline.
    assert!(text.contains("\n# rule 4 (state) sees radio choices only: a boolean toggle's state is not in the files"), "{text}");
    assert!(
        text.contains("# apps: 2 (1 from the harvest cache, 1 more installed)\n"),
        "{text}"
    );
    assert!(text.ends_with("\na \"Name\" [cache] /usr/bin/x: no harvested menus\n\nb \"Name\" [installed] /usr/bin/x: no harvested menus\n"), "{text}");
    assert!(render(&[], false).contains("# apps: 0 (0 from the harvest cache)\n"));
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn the_cache_names_the_apps_sorted_by_file() {
    let dir = tempfile::tempdir().unwrap();
    let h = dir.path().join("harvest");
    write(
        &h.join("b.json"),
        r#"{"version":4,"app_id":"org.b","draft":{"identity":{"path":"/usr/bin/b"}}}"#,
    );
    write(
        &h.join("a.json"),
        r#"{"version":5,"app_id":null,"draft":{"identity":{"path":"/usr/bin/a"}}}"#,
    );
    write(&h.join("c.json"), "not json");
    write(&h.join(".d.json.1.0.tmp"), "{}");
    write(&h.join(".e.json"), "{}");
    write(&h.join("f.txt"), "{}");
    let got = cached_apps(Some(dir.path()));
    assert_eq!(
        got,
        [
            ("/usr/bin/a".to_string(), Some(PathBuf::from("/usr/bin/a"))),
            ("org.b".to_string(), Some(PathBuf::from("/usr/bin/b"))),
            (h.join("c.json").display().to_string(), None),
        ]
    );
    assert!(cached_apps(None).is_empty());
    assert!(cached_apps(Some(&dir.path().join("missing"))).is_empty());
}

#[test]
fn installed_apps_are_the_top_level_desktop_files_once() {
    let dir = tempfile::tempdir().unwrap();
    let (user, system) = (dir.path().join("user"), dir.path().join("sys"));
    write(&user.join("applications/org.a.desktop"), "");
    write(&system.join("applications/org.a.desktop"), "");
    write(&system.join("applications/org.c.desktop"), "");
    write(&system.join("applications/kde4/org.k.desktop"), "");
    write(&system.join("applications/readme.txt"), "");
    std::fs::create_dir_all(system.join("applications/dir.desktop")).unwrap();
    assert_eq!(
        installed_ids(&[user, system, dir.path().join("none")]),
        ["org.a", "org.c"]
    );
}

/// Every file under `root` with its bytes.
fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = vec![];
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().filter_map(Result::ok) {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push((p.clone(), std::fs::read(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn a_run_over_the_cache_and_installed_apps_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bundle = support::GResourceBuilder::new()
        .file(
            "/org/gnome/papers/ui/window.ui",
            super::untitled_papers::fixture("window.ui").as_bytes(),
        )
        .compressed(
            "/org/gnome/papers/ui/document-view.ui",
            super::untitled_papers::fixture("document-view.ui").as_bytes(),
        )
        .build();
    let elf = support::ElfBuilder::new()
        .section(".gresource.app", &bundle)
        .build_id(&[1, 2, 3, 4])
        .build();
    support::write_exe(&root.join("bin/papers"), &elf);
    support::write_desktop(
        root,
        "org.example.Papers",
        "[Desktop Entry]\nName=Document Viewer\nExec=papers %U\nType=Application\n",
    );
    support::write_desktop(
        root,
        "org.example.Gone",
        "[Desktop Entry]\nName=Gone\nExec=not-there\nType=Application\n",
    );
    let binary = std::fs::canonicalize(root.join("bin/papers")).unwrap();
    let cache = root.join("cache");
    // A stale cache entry (an old version, a draft with no menus): the
    // report never takes the draft, only the app and binary it names.
    write(
        &cache.join("harvest/papers.json"),
        &format!(
            r#"{{"version":4,"app_id":"org.example.Papers","draft":{{"identity":{{"path":"{}"}},"menus":[]}}}}"#,
            binary.display()
        ),
    );
    let env = HarvestEnv {
        data_dirs: vec![root.join("share")],
        path_dirs: vec![root.join("bin")],
        lib_dirs: vec![root.join("lib")],
        cache_dir: Some(cache.clone()),
    };
    let before = snapshot(root);
    let (mut out, mut err) = (vec![], vec![]);
    assert_eq!(
        run(&["--installed".into()], env.clone(), &mut out, &mut err),
        0
    );
    let text = String::from_utf8(out).unwrap();
    assert_eq!(snapshot(root), before, "the run wrote a file");
    assert!(err.is_empty(), "{}", String::from_utf8_lossy(&err));
    assert!(
        text.contains("# apps: 2 (1 from the harvest cache, 1 more installed)\n"),
        "{text}"
    );
    let gone = text
        .lines()
        .find(|l| l.starts_with("org.example.Gone "))
        .unwrap();
    assert!(
        gone.starts_with("org.example.Gone \"Gone\" [installed]: not harvested: "),
        "{gone}"
    );
    let papers = &text[text.find("org.example.Papers ").unwrap()..];
    assert!(papers.contains(" [cache] "), "{papers}");
    for line in [
        "    [Sign Digitally…] -> File (majority); votes: Sign Digitally…=File/verb\n",
        "    [Continuous, Dual, Odd Pages Left, Right to Left Document] -> View (majority); votes: Continuous=View/verb, Dual=View/verb, Odd Pages Left=View/verb\n",
        "    [Document Properties] -> File (majority); votes: Document Properties=File/verb\n",
    ] {
        assert!(papers.contains(line), "{papers}");
    }
    // Without --installed only the cache's app; the same output twice.
    let once = |env: HarvestEnv| {
        let mut out = vec![];
        assert_eq!(run(&[], env, &mut out, &mut vec![]), 0);
        String::from_utf8(out).unwrap()
    };
    let first = once(env.clone());
    assert!(
        first.contains("# apps: 1 (1 from the harvest cache)\n") && !first.contains("Gone"),
        "{first}"
    );
    assert_eq!(once(env.clone()), first);
    assert_eq!(snapshot(root), before);
}

#[test]
fn unknown_arguments_are_refused() {
    for args in [
        vec!["--json"],
        vec!["org.gnome.Papers"],
        vec!["--installed", "--installed"],
    ] {
        let args: Vec<String> = args.into_iter().map(String::from).collect();
        let (mut out, mut err) = (vec![], vec![]);
        assert_eq!(
            run(&args, HarvestEnv::default(), &mut out, &mut err),
            2,
            "{args:?}"
        );
        assert!(out.is_empty());
        assert!(String::from_utf8(err)
            .unwrap()
            .contains("usage: snake dump --placements [--installed]"));
    }
}
