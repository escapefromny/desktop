//! The data snapshot (MR-7, MR-15(3)): the configs checkout's menus/,
//! accels/ and borders/ go to /usr/share/escapefromny, each tree its
//! *.json files only, staged and swapped in whole. The keys tree is in
//! keys_tree.rs. Nothing here touches the machine (see support/mod.rs).

mod support;

#[path = "../../../tools/configs_dir.rs"]
mod configs_dir;

use std::fs;
use std::path::Path;

use support::repo::{self, ACCELS, BORDERS, MENUS};
use support::*;

fn tree(s: &Scratch, name: &str) -> std::path::PathBuf {
    s.staged(&format!("{SHARE}/{name}"))
}

/// The installer with EFNY_CONFIGS_DIR set, into DESTDIR.
fn with_configs(s: &Scratch, args: &[&str], configs: &Path) -> std::process::Output {
    run(s.command("sh", args, true).env("EFNY_CONFIGS_DIR", configs))
}

#[test]
fn the_default_is_the_configs_checkout_next_to_the_repository() {
    let s = Scratch::new("data-default");
    let out = ok(&s.stage(&["install"]));
    let configs = s.configs().canonicalize().unwrap().display().to_string();
    for name in ["menus", "accels", "borders"] {
        assert!(
            out.contains(&format!(
                "# replace {}/{name} with {configs}/{name}\n",
                s.sys(SHARE)
            )),
            "{out}"
        );
    }
    assert_eq!(tree_files(&tree(&s, "menus")), pairs(&MENUS));
    assert_eq!(tree_files(&tree(&s, "accels")), pairs(&ACCELS));
    assert_eq!(tree_files(&tree(&s, "borders")), pairs(&BORDERS));
    assert_eq!(names(&s.staged(SHARE)), ["accels", "borders", "menus"]);
}

#[test]
fn efny_configs_dir_names_another_checkout() {
    let s = Scratch::new("data-env");
    let other = s.dir.join("other");
    repo::configs(&other);
    fs::write(other.join("menus/only-here.json"), "{}\n").unwrap();
    ok(&with_configs(&s, &["install"], &other));
    assert!(tree(&s, "menus").join("only-here.json").is_file());
}

#[test]
fn a_missing_or_incomplete_configs_checkout_is_refused_before_anything() {
    let s = Scratch::new("data-bad");
    let make = |name: &str, dirs: &[&str]| {
        let root = s.dir.join(name);
        for d in dirs {
            fs::create_dir_all(root.join(d)).unwrap();
        }
        root
    };
    let no_borders = make("no-borders", &["menus", "accels"]);
    let no_menus = make("no-menus", &["accels", "borders"]);
    let no_accels = make("no-accels", &["menus", "borders"]);
    let file = s.dir.join("a-file");
    fs::write(&file, "x").unwrap();
    // A relative path is refused even where it names a checkout (the
    // scratch's configs/, from the directory the script runs in).
    assert!(s.configs().join("menus").is_dir());
    let cases: [(&Path, &str); 8] = [
        (Path::new(""), "EFNY_CONFIGS_DIR is set but empty"),
        (
            Path::new("configs"),
            "EFNY_CONFIGS_DIR must be an absolute path: 'configs'; nothing was changed",
        ),
        (
            Path::new("./configs/"),
            "EFNY_CONFIGS_DIR must be an absolute path: './configs/'",
        ),
        (
            Path::new("/nonexistent/configs"),
            "/nonexistent/configs is not a configs checkout: it has no menus/ directory",
        ),
        (
            &no_borders,
            "it has no borders/ directory (EFNY_CONFIGS_DIR names the checkout); nothing was changed",
        ),
        (&no_menus, "it has no menus/ directory"),
        (&no_accels, "it has no accels/ directory"),
        (&file, "is not a configs checkout"),
    ];
    for (configs, needle) in cases {
        for args in [&["install"][..], &["install", "--dry-run"]] {
            refused(&with_configs(&s, args, configs), 1, needle);
        }
        refused(
            &run(s
                .command("sh", &["install"], false)
                .env("EFNY_CONFIGS_DIR", configs)),
            1,
            needle,
        );
        assert!(!s.dest().exists(), "{configs:?}");
        assert_eq!(s.calls(), "", "{configs:?}");
        assert_eq!(s.builds(), "", "{configs:?}: refused before building");
    }
    // The default, when there is no checkout next to the repository.
    fs::remove_dir_all(s.configs()).unwrap();
    let out = s.stage(&["install"]);
    refused(
        &out,
        1,
        &format!("no configs checkout at {}", s.dir.join("configs").display()),
    );
    refused(
        &out,
        1,
        "or set EFNY_CONFIGS_DIR to one; nothing was changed",
    );
}

#[test]
fn only_the_json_files_directly_in_each_tree_are_installed() {
    let s = Scratch::new("data-json");
    let menus = s.configs().join("menus");
    fs::create_dir_all(menus.join("sub")).unwrap();
    fs::write(menus.join("sub/deep.json"), "{}").unwrap();
    fs::write(menus.join(".hidden.json"), "{}").unwrap();
    fs::write(menus.join("notes.txt"), "x").unwrap();
    // An empty tree installs empty.
    for f in fs::read_dir(s.configs().join("accels")).unwrap() {
        fs::remove_file(f.unwrap().path()).unwrap();
    }
    ok(&s.stage(&["install"]));
    assert_eq!(tree_files(&tree(&s, "menus")), pairs(&MENUS));
    assert!(tree(&s, "accels").is_dir() && names(&tree(&s, "accels")).is_empty());
    assert_eq!(
        tree_files(&tree(&s, "borders")),
        pairs(&BORDERS),
        "no FORMAT.md or .gitkeep"
    );
}

#[test]
fn installing_again_replaces_each_tree_and_leaves_its_neighbours() {
    let s = Scratch::new("data-again");
    ok(&s.stage(&["install"]));
    // A file nobody shipped, leftovers of an interrupted run, a directory
    // of someone else's, and the user's own overrides.
    write(&tree(&s, "menus").join("hand-added.json"), "x");
    fs::create_dir_all(s.staged(&format!("{SHARE}/.menus.new"))).unwrap();
    fs::create_dir_all(s.staged(&format!("{SHARE}/.borders.old/x"))).unwrap();
    write(&s.staged(&format!("{SHARE}/theirs/file")), "theirs\n");
    let user = s.home().join(".config/escapefromny/menus/names.json");
    write(&user, "mine");
    fs::write(s.configs().join("menus/org.x.App.json"), "v2").unwrap();
    fs::write(s.configs().join("borders/New.json"), "n").unwrap();

    let out = ok(&s.stage(&["install"]));
    let share = s.staged(SHARE).display().to_string();
    assert!(
        out.contains(&format!("+ mv {share}/menus {share}/.menus.old\n")),
        "{out}"
    );
    assert_eq!(names(&tree(&s, "menus")), ["names.json", "org.x.App.json"]);
    assert_eq!(read(&tree(&s, "menus").join("org.x.App.json")), "v2");
    assert_eq!(names(&tree(&s, "borders")), ["New.json", "RustDesk.json"]);
    assert_eq!(
        names(&s.staged(SHARE)),
        ["accels", "borders", "menus", "theirs"]
    );
    assert_eq!(read(&user), "mine");
}

#[test]
fn a_dry_run_plans_the_swap_and_changes_nothing() {
    let s = Scratch::new("data-dry");
    ok(&s.stage(&["install"]));
    let before = tree_files(&s.dest());
    fs::write(s.configs().join("menus/org.x.App.json"), "v2").unwrap();
    let out = ok(&s.stage(&["install", "--dry-run"]));
    let (d, c) = (
        s.staged(SHARE).display().to_string(),
        s.configs().canonicalize().unwrap().display().to_string(),
    );
    in_order(
        &out,
        &[
            &format!("# replace {}/menus with {c}/menus\n", s.sys(SHARE)),
            &format!("+ rm -rf {d}/.menus.new {d}/.menus.old\n"),
            &format!("+ install -d -m 0755 {d}\n"),
            &format!("+ install -d -m 0755 {d}/.menus.new\n"),
            &format!(
                "+ install -m 0644 {c}/menus/names.json {c}/menus/org.x.App.json {d}/.menus.new/\n"
            ),
            &format!("+ mv {d}/menus {d}/.menus.old\n"),
            &format!("+ mv {d}/.menus.new {d}/menus\n"),
            &format!("+ rm -rf {d}/.menus.old\n"),
            &format!("# replace {}/borders with {c}/borders\n", s.sys(SHARE)),
            // The data goes in before the binary.
            &format!("{}\n", s.staged(SNAKE_EXE).display()),
        ],
    );
    assert!(out.ends_with("dry run: nothing was changed.\n"), "{out}");
    assert_eq!(tree_files(&s.dest()), before);
}

#[test]
fn a_failed_copy_leaves_the_installed_tree_and_installs_nothing_more() {
    let s = Scratch::new("data-copy-fail");
    ok(&s.stage(&["install"]));
    fs::remove_file(s.staged(SNAKE_EXE)).unwrap();
    // A directory named like a data file cannot be copied.
    fs::create_dir_all(s.configs().join("accels/broken.json")).unwrap();
    let out = s.stage(&["install"]);
    refused(
        &out,
        1,
        &format!("{}/accels was left as it was", s.sys(SHARE)),
    );
    assert_eq!(tree_files(&tree(&s, "accels")), pairs(&ACCELS));
    assert_eq!(
        names(&s.staged(SHARE)),
        ["accels", "borders", "menus"],
        "no staging left"
    );
    assert!(
        !s.staged(SNAKE_EXE).exists(),
        "nothing after the data is installed"
    );
    assert!(s.builds_left().is_empty());
}

#[test]
fn a_failed_swap_puts_the_previous_tree_back() {
    let s = Scratch::new("data-swap-fail");
    ok(&s.stage(&["install"]));
    fs::write(s.configs().join("borders/RustDesk.json"), "v2").unwrap();
    // mv fails to move the new borders tree into place, and works otherwise.
    s.stub(
        "mv",
        "#!/bin/sh\ncase \"$1\" in *.borders.new) exit 1 ;; esac\nexec /usr/bin/mv \"$@\"\n",
    );
    let out = s.stage(&["install"]);
    refused(&out, 1, "the previous tree, if any, was put back");
    assert_eq!(tree_files(&tree(&s, "borders")), pairs(&BORDERS));
    assert_eq!(names(&s.staged(SHARE)), ["accels", "borders", "menus"]);
}

#[test]
fn the_script_installs_where_snake_reads() {
    let script = fs::read_to_string(install_dir().join("install.sh")).unwrap();
    assert!(
        script.contains(&format!("\nSHARE={SHARE}\n")),
        "install.sh SHARE"
    );
    assert!(
        script.contains("\nDATA=\"menus accels borders\"\n"),
        "install.sh DATA"
    );
    let src = |p: &str| fs::read_to_string(repo_root().join("crates/snake").join(p)).unwrap();
    assert!(
        src("src/config/curated/lookup.rs")
            .contains(&format!("SHIPPED_MENUS_DIR: &str = \"{SHARE}/menus\";"))
    );
    assert!(
        src("src/config/accels/mod.rs")
            .contains(&format!("SHIPPED_ACCELS_DIR: &str = \"{SHARE}/accels\";"))
    );
    assert!(
        src("src/config/borders/mod.rs")
            .contains(&format!("SHIPPED_BORDERS_DIR: &str = \"{SHARE}/borders\";")),
        "snake's SHIPPED_BORDERS_DIR"
    );
}

/// The real configs checkout, found as every crate's tests find it
/// (tools/configs_dir.rs: EFNY_CONFIGS_DIR, absolute, or configs/ next to
/// this repository; missing is a failure, never a skip), stages whole:
/// every JSON file directly in menus/, accels/ and borders/, and every
/// .toml file of keys/, nothing else.
#[test]
fn the_real_configs_checkout_stages_whole() {
    let configs = configs_dir::configs_dir("menus");
    let s = Scratch::new("data-real");
    ok(&with_configs(&s, &["install", "--with-keys"], &configs));
    for name in ["menus", "accels", "borders"] {
        let want: Vec<_> = tree_files(&configs.join(name))
            .into_iter()
            .filter(|(n, _)| n.ends_with(".json") && !n.contains('/') && !n.starts_with('.'))
            .collect();
        assert!(!want.is_empty(), "{name}");
        assert_eq!(tree_files(&tree(&s, name)), want, "{name}");
    }
    let want: Vec<_> = tree_files(&configs.join("keys"))
        .into_iter()
        .filter(|(n, _)| n.ends_with(".toml") && !n.split('/').any(|p| p.starts_with('.')))
        .collect();
    assert!(!want.is_empty(), "keys");
    assert_eq!(tree_files(&tree(&s, "keys")), want, "keys");
}
