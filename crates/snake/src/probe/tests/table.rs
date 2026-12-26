//! Writing the probe's result into a format-1 table.

use std::path::Path;

use super::super::pair::Key;
use super::super::table::{merge, today, write, NewBuild};
use crate::config::accels::{load, parse};

const ID: &str = "org.example.Viewer";
const BUILD: &str = "0a27a4a637257badb881fae0248d6a78fd24a936";
const OTHER: &str = "00112233445566778899aabbccddeeff00112233";

fn key(action: &str, accel: &str) -> Key {
    Key {
        action: action.into(),
        target: None,
        accel: accel.into(),
    }
}

fn build(build_id: &str, date: &str, keys: Vec<Key>) -> NewBuild {
    NewBuild {
        build_id: build_id.into(),
        tool: "snake probe-accels 0.1.0".into(),
        date: date.into(),
        keys,
    }
}

fn keys() -> Vec<Key> {
    let mut zoom = key("win.zoom", "<Primary>plus");
    zoom.target = Some("in".into());
    vec![
        key("app.preferences", "<Primary>comma"),
        key("win.close", "<Primary>w"),
        zoom,
    ]
}

fn path() -> &'static Path {
    Path::new("/out/org.example.Viewer.json")
}

const NEW: &str = r#"{
  "format": 1,
  "app_id": "org.example.Viewer",
  "_note": "Runtime keys read from the app's opened shortcuts dialog by snake probe-accels; see FORMAT.md",
  "builds": [
    {
      "build_id": "0a27a4a637257badb881fae0248d6a78fd24a936",
      "tool": "snake probe-accels 0.1.0",
      "date": "2026-12-08",
      "accels": [
        { "action": "app.preferences", "accel": "<Primary>comma" },
        { "action": "win.close", "accel": "<Primary>w" },
        { "action": "win.zoom", "target": "in", "accel": "<Primary>plus" }
      ]
    }
  ]
}
"#;

#[test]
fn a_new_file_holds_the_build_in_a_fixed_layout_and_loads() {
    let text = merge(None, path(), ID, &build(BUILD, "2026-12-08", keys())).unwrap();
    assert_eq!(text, NEW);
    let t = parse(&text, path()).unwrap();
    let b = t.build(BUILD).unwrap();
    assert_eq!(b.accels.len(), 3);
    assert_eq!(b.accels[2].target.as_deref(), Some("in"));
}

#[test]
fn probing_the_same_build_again_changes_only_the_date() {
    let first = merge(None, path(), ID, &build(BUILD, "2026-12-08", keys())).unwrap();
    let again = merge(
        Some(&first),
        path(),
        ID,
        &build(BUILD, "2026-12-08", keys()),
    )
    .unwrap();
    assert_eq!(again, first);
    let later = merge(
        Some(&first),
        path(),
        ID,
        &build(BUILD, "2027-01-02", keys()),
    )
    .unwrap();
    assert_eq!(later, first.replace("2026-12-08", "2027-01-02"));
}

#[test]
fn an_app_with_no_runtime_keys_gets_an_empty_entry() {
    let text = merge(None, path(), ID, &build(BUILD, "2026-12-08", vec![])).unwrap();
    assert!(text.contains("\"accels\": []"), "{text}");
    assert!(parse(&text, path())
        .unwrap()
        .build(BUILD)
        .unwrap()
        .accels
        .is_empty());
}

/// A hand-kept file: another build first, comments at each level.
const KEPT: &str = r#"{"builds": [
  {"_why": "the distribution's", "build_id": "00112233445566778899aabbccddeeff00112233", "tool": "snake probe-accels 0.0.9", "date": "2026-01-01",
   "accels": [{"action": "win.close", "accel": "<Ctrl>W", "_seen": "by hand"}]},
  {"build_id": "0a27a4a637257badb881fae0248d6a78fd24a936", "tool": "old", "date": "2026-02-02", "_x": 1,
   "accels": [{"action": "app.quit", "accel": "<Primary>q"}]}
 ], "format": 1, "app_id": "org.example.viewer", "_note": "mine"}"#;

#[test]
fn the_same_build_is_replaced_in_place_and_others_and_comments_stay() {
    let text = merge(Some(KEPT), path(), ID, &build(BUILD, "2026-12-08", keys())).unwrap();
    let t = parse(&text, path()).unwrap();
    assert_eq!(t.app_id, "org.example.viewer");
    let ids: Vec<&str> = t.builds.iter().map(|b| b.build_id.as_str()).collect();
    assert_eq!(ids, [OTHER, BUILD]);
    // The other build is untouched (its key as it was written).
    let other = t.build(OTHER).unwrap();
    assert_eq!(
        (other.tool.as_str(), other.accels.len()),
        ("snake probe-accels 0.0.9", 1)
    );
    assert!(
        text.contains(r#"{ "action": "win.close", "accel": "<Ctrl>W", "_seen": "by hand" }"#),
        "{text}"
    );
    assert!(text.contains(r#""_why": "the distribution's""#));
    assert!(text.contains(r#""_note": "mine""#));
    // The probed build is the new one, wholly: its old comment and key go.
    let ours = t.build(BUILD).unwrap();
    assert_eq!(
        (ours.tool.as_str(), ours.date.as_str(), ours.accels.len()),
        ("snake probe-accels 0.1.0", "2026-12-08", 3)
    );
    assert!(!text.contains("app.quit") && !text.contains("\"_x\""));
}

#[test]
fn a_new_build_is_added_after_the_others() {
    let first = merge(
        None,
        path(),
        ID,
        &build(OTHER, "2026-01-01", vec![key("app.quit", "<Primary>q")]),
    )
    .unwrap();
    let text = merge(
        Some(&first),
        path(),
        ID,
        &build(BUILD, "2026-12-08", keys()),
    )
    .unwrap();
    let t = parse(&text, path()).unwrap();
    let ids: Vec<&str> = t.builds.iter().map(|b| b.build_id.as_str()).collect();
    assert_eq!(ids, [OTHER, BUILD]);
    assert_eq!(t.build(OTHER).unwrap().accels[0].action, "app.quit");
}

#[test]
fn a_file_that_does_not_load_or_names_another_app_is_never_written_over() {
    let b = build(BUILD, "2026-12-08", keys());
    for bad in [
        "not json",
        r#"{"format": 2, "app_id": "org.example.Viewer", "builds": []}"#,
        r#"{"format": 1, "app_id": "org.example.Viewer", "builds": [{"build_id": "XYZ", "tool": "t", "date": "2026-12-08", "accels": []}]}"#,
        r#"{"format": 1, "app_id": "org.example.Viewer", "app_id": "org.example.Viewer", "builds": []}"#,
    ] {
        let e = merge(Some(bad), path(), ID, &b).unwrap_err();
        assert!(
            e.starts_with("not writing over a file that does not load"),
            "{bad}: {e}"
        );
    }
    let other = NEW.replace("org.example.Viewer", "org.example.Other");
    let e = merge(Some(&other), path(), ID, &b).unwrap_err();
    assert!(e.contains("names \"org.example.Other\""), "{e}");
}

#[test]
fn a_build_snake_would_not_load_is_not_written() {
    let mut b = build(
        BUILD,
        "2026-12-08",
        vec![
            key("win.close", "<Primary>w"),
            key("win.close", "<Primary>q"),
        ],
    );
    assert!(merge(None, path(), ID, &b)
        .unwrap_err()
        .starts_with("the new table does not load"));
    b.keys = vec![key("win.close", "<Meta>w")];
    assert!(merge(None, path(), ID, &b).is_err());
    b.keys = vec![];
    b.build_id = "NOT-HEX".into();
    assert!(merge(None, path(), ID, &b).is_err());
}

#[test]
fn write_creates_replaces_and_refuses_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let b = build(BUILD, "2026-12-08", keys());
    let p = write(dir.path(), ID, &b).unwrap();
    assert_eq!(p, dir.path().join("org.example.Viewer.json"));
    assert_eq!(std::fs::read_to_string(&p).unwrap(), NEW);
    assert!(load(&p).is_ok());
    // Again: the same file, the same bytes, no temporary left.
    write(dir.path(), ID, &b).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), NEW);
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, ["org.example.Viewer.json"]);
    // A broken file stays as it was.
    std::fs::write(&p, "{broken").unwrap();
    assert!(write(dir.path(), ID, &b).is_err());
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "{broken");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn an_existing_file_named_in_another_case_is_the_one_merged() {
    let dir = tempfile::tempdir().unwrap();
    let lower = dir.path().join("org.example.viewer.json");
    std::fs::write(
        &lower,
        merge(None, &lower, ID, &build(OTHER, "2026-01-01", vec![])).unwrap(),
    )
    .unwrap();
    let p = write(dir.path(), ID, &build(BUILD, "2026-12-08", keys())).unwrap();
    assert_eq!(p, lower);
    assert_eq!(load(&p).unwrap().builds.len(), 2);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn today_is_a_date_the_format_takes() {
    let d = today();
    let text = merge(None, path(), ID, &build(BUILD, &d, vec![])).unwrap();
    assert!(parse(&text, path()).is_ok(), "{d}");
}

#[test]
fn today_is_the_local_date() {
    let date = || {
        let out = std::process::Command::new("/usr/bin/date")
            .arg("+%F")
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    let (before, ours, after) = (date(), today(), date());
    assert!(
        ours == before || ours == after,
        "{ours} vs {before}/{after}"
    );
}
