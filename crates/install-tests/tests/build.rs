//! The build (MR-10): every install builds snake, efny-dock, efny-menubar,
//! cabbie and the extension from this checkout into a new directory of its
//! own under the user's cache, outside the repository, removed when the run
//! exits; the built binaries must report this tree's version. cargo, tsc and
//! glib-compile-schemas are stubs (see support/stubs.rs).

mod support;

use std::fs;

use support::*;

/// The build directory a run used, from cargo's `--target-dir`.
fn build_dirs(s: &Scratch) -> Vec<String> {
    s.builds()
        .lines()
        .filter_map(|l| l.split(" --target-dir ").nth(1))
        .map(|rest| {
            rest.split(' ')
                .next()
                .unwrap()
                .trim_end_matches("/cargo")
                .to_owned()
        })
        .collect()
}

#[test]
fn the_build_runs_from_this_checkout_into_a_new_directory_of_its_own() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("build-{shell}"));
        let out = ok(&s.stage_in(shell, &["install", "--with-keys"]));
        let dirs = build_dirs(&s);
        assert_eq!(dirs.len(), 1, "{shell}\n{}", s.builds());
        let build = &dirs[0];
        let cache = s.home().join(".cache/escapefromny").display().to_string();
        assert!(
            build.starts_with(&format!("{cache}/build.")),
            "{shell} {build}"
        );
        let repo = s.repo().canonicalize().unwrap().display().to_string();
        let ext = format!("{repo}/extension");
        assert_eq!(
            s.builds(),
            format!(
                "cargo build --release --locked --manifest-path {repo}/Cargo.toml --target-dir {build}/cargo -p escapefromny -p efny-dock -p efny-menubar -p cabbie\n\
                 tsc -p {ext}/tsconfig.json --outDir {build}/extension\n\
                 glib-compile-schemas --strict {build}/extension/schemas\n\
                 cabbie check {}\n",
                s.configs().canonicalize().unwrap().join("keys").display()
            ),
            "{shell}"
        );
        assert!(
            out.contains(&format!("# build EscapeFromNY {VERSION} from {repo}\n")),
            "{out}"
        );
        assert!(s.builds_left().is_empty(), "{shell}: removed at exit");
    }
}

#[test]
fn without_the_keys_cabbie_is_not_built() {
    let s = Scratch::new("build-nokeys");
    ok(&s.stage(&["install"]));
    let cargo = s.builds().lines().next().unwrap().to_owned();
    assert!(
        cargo.ends_with(" -p escapefromny -p efny-dock -p efny-menubar"),
        "{cargo}"
    );
    assert!(!s.builds().contains("cabbie check"), "{}", s.builds());
}

#[test]
fn every_run_builds_afresh_and_never_installs_an_earlier_build() {
    let s = Scratch::new("build-fresh");
    // A build an earlier (killed) run left behind, with a stale snake.
    let stale = s
        .home()
        .join(".cache/escapefromny/build.stale/cargo/release/snake");
    write_exec(&stale, &stubs::snake_bin("stale"));
    ok(&s.stage(&["install"]));
    s.set_bin("snake", &stubs::snake_bin("second"));
    ok(&s.stage(&["install"]));
    let dirs = build_dirs(&s);
    assert_eq!(dirs.len(), 2);
    assert_ne!(dirs[0], dirs[1], "a new directory every run");
    assert_eq!(read(&s.staged(SNAKE_EXE)), stubs::snake_bin("second"));
    assert_eq!(
        s.builds_left(),
        ["build.stale"],
        "only the run's own dir is removed"
    );
}

#[test]
fn the_build_dir_follows_an_absolute_xdg_cache_home_and_ignores_cargo_target_dir() {
    let s = Scratch::new("build-xdg");
    let cache = s.dir.join("xdg-cache");
    ok(&run(s
        .command("sh", &["install"], true)
        .env("XDG_CACHE_HOME", &cache)
        .env("CARGO_TARGET_DIR", s.dir.join("shared-target"))));
    assert!(build_dirs(&s)[0].starts_with(&format!("{}/escapefromny/build.", cache.display())));
    ok(&run(s
        .command("sh", &["install"], true)
        .env("XDG_CACHE_HOME", "relative")));
    let home_cache = s.home().join(".cache/escapefromny").display().to_string();
    assert!(build_dirs(&s)[1].starts_with(&home_cache), "{}", s.builds());
    assert!(!s.dir.join("shared-target").exists());
}

/// Asserts the run failed with `needle`, changing nothing and leaving no
/// build behind.
fn refused_unchanged(s: &Scratch, out: &std::process::Output, needle: &str) {
    refused(out, 1, needle);
    assert!(!s.dest().exists(), "{}", stdout(out));
    assert!(s.builds_left().is_empty());
    assert_eq!(s.calls(), "");
}

#[test]
fn a_binary_reporting_another_version_is_refused_before_any_change() {
    let s = Scratch::new("build-version");
    s.set_bin("snake", "#!/bin/sh\necho 'snake 0.1.0'\n");
    let out = s.stage(&["install"]);
    refused_unchanged(
        &s,
        &out,
        "reports 'snake 0.1.0', not 'snake 0.2.0'; nothing was changed",
    );

    s.set_bin("snake", &stubs::snake_bin("built"));
    s.set_bin("cabbie", "#!/bin/sh\necho 'cabbie 0.1.1'\n");
    let out = s.stage(&["install", "--with-keys"]);
    refused_unchanged(
        &s,
        &out,
        "reports 'cabbie 0.1.1', not 'cabbie 0.2.0'; nothing was changed",
    );

    s.set_bin("cabbie", "#!/bin/sh\nexit 1\n");
    let out = s.stage(&["install", "--with-keys"]);
    refused_unchanged(
        &s,
        &out,
        "/cargo/release/cabbie --version failed; nothing was changed",
    );
}

#[test]
fn an_extension_of_another_version_is_refused_before_building() {
    let s = Scratch::new("build-ext-version");
    let meta = s.repo().join("extension/resources/metadata.json");
    for text in [
        "{\"version-name\": \"0.1.0\"}\n",
        "{\"uuid\": \"snake@escapefromny\"}\n",
    ] {
        fs::write(&meta, text).unwrap();
        let out = s.stage(&["install"]);
        refused_unchanged(&s, &out, "the extension's version-name is '");
        assert_eq!(s.builds(), "", "nothing is built");
    }
    fs::write(s.repo().join("Cargo.toml"), "[workspace]\n").unwrap();
    refused_unchanged(
        &s,
        &s.stage(&["install"]),
        "Cargo.toml has no [workspace.package] version",
    );
}

#[test]
fn missing_build_tools_are_refused_before_building() {
    let s = Scratch::new("build-tools");
    s.patch(
        "lib/build.sh",
        "command -v cargo",
        "command -v efny-test-no-cargo",
    );
    refused_unchanged(&s, &s.stage(&["install"]), "no cargo on PATH");
    let s = Scratch::new("build-schemas");
    s.patch(
        "lib/build.sh",
        "command -v glib-compile-schemas",
        "command -v efny-test-no-gcs",
    );
    refused_unchanged(
        &s,
        &s.stage(&["install"]),
        "no glib-compile-schemas on PATH",
    );
    let s = Scratch::new("build-tsc");
    fs::remove_file(s.repo().join("extension/node_modules/.bin/tsc")).unwrap();
    let out = s.stage(&["install", "--dry-run"]);
    refused_unchanged(&s, &out, "run `npm ci` in ");
    assert_eq!(s.builds(), "");
    let s = Scratch::new("build-noext");
    fs::remove_dir_all(s.repo().join("extension")).unwrap();
    refused_unchanged(&s, &s.stage(&["install"]), "no extension at ");
}

#[test]
fn a_failed_build_changes_nothing_and_leaves_no_build() {
    for tool in ["cargo", "glib-compile-schemas"] {
        let s = Scratch::new(&format!("build-fail-{tool}"));
        s.stub(tool, "#!/bin/sh\necho broken >&2\nexit 101\n");
        let out = s.stage(&["install", "--with-keys"]);
        assert_ne!(out.status.code(), Some(0), "{tool}");
        assert!(!s.dest().exists(), "{tool}");
        assert!(s.builds_left().is_empty(), "{tool}");
    }
    let s = Scratch::new("build-fail-tsc");
    write_exec(
        &s.repo().join("extension/node_modules/.bin/tsc"),
        "#!/bin/sh\nexit 2\n",
    );
    assert_ne!(s.stage(&["install"]).status.code(), Some(0));
    assert!(!s.dest().exists());
    assert!(s.builds_left().is_empty());
}

#[test]
fn a_dry_run_builds_nothing_and_prints_the_build() {
    let s = Scratch::new("build-dry");
    let out = ok(&s.stage(&["install", "--with-keys", "--dry-run"]));
    assert_eq!(s.builds(), "");
    assert!(!s.home().join(".cache").exists(), "{out}");
    let cache = s.home().join(".cache/escapefromny").display().to_string();
    let repo = s.repo().canonicalize().unwrap().display().to_string();
    in_order(
        &out,
        &[
            &format!("+ mkdir -p {cache}\n"),
            &format!("+ mktemp -d {cache}/build.XXXXXX\n"),
            &format!(
                "+ cargo build --release --locked --manifest-path {repo}/Cargo.toml --target-dir {cache}/build.XXXXXX/cargo -p escapefromny -p efny-dock -p efny-menubar -p cabbie\n"
            ),
            &format!(
                "+ {repo}/extension/node_modules/.bin/tsc -p {repo}/extension/tsconfig.json --outDir {cache}/build.XXXXXX/extension\n"
            ),
            &format!("+ cp -R {repo}/extension/resources/. {cache}/build.XXXXXX/extension/\n"),
            &format!(
                "+ cp {repo}/extension/src/roundedCorners/effect/shader/rounded.frag {cache}/build.XXXXXX/extension/roundedCorners/effect/shader/\n"
            ),
            &format!("+ glib-compile-schemas --strict {cache}/build.XXXXXX/extension/schemas\n"),
            "(after the build, which a dry run does not do)\n",
        ],
    );
}
