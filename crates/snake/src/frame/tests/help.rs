//! The Help menu's homepage, from AppStream metainfo.

use std::path::PathBuf;

use tempfile::TempDir;

use super::*;
use crate::frame::homepage::{find_homepage, metainfo_dirs_from, parse_homepage};

const METAINFO: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<component type="desktop-application">
  <id>org.example.Foo</id>
  <url type="bugtracker">https://example.org/bugs</url>
  <url type="homepage">https://example.org/?a=1&amp;b=2</url>
</component>
"#;

#[test]
fn homepage_present_is_the_last_baseline_item_in_help_and_opens_as_a_url() {
    let f = build(&FrameInput {
        app_name: "Foo".into(),
        menus: vec![menu("Help", vec![gm("Report a Bug", "app.report-bug")])],
        layout: vec![],
        homepage: Some("https://example.org".into()),
        ..FrameInput::default()
    });
    assert_eq!(labels(&f, "help"), ["Help", "Homepage", "—", "Report a Bug"]);
    let rendered = f.render("k:help", &Exported).unwrap();
    assert_eq!(rendered[1].url, "https://example.org");
    assert!(rendered[1].id.is_empty() && rendered[1].action.is_empty());
}

#[test]
fn homepage_absent_leaves_it_out() {
    assert!(!labels(&frame(vec![]), "help").contains(&"Homepage".to_string()));
}

#[test]
fn parses_the_homepage_url_and_skips_other_urls() {
    assert_eq!(parse_homepage(METAINFO).as_deref(), Some("https://example.org/?a=1&b=2"));
    let single = "<url type='homepage'> http://x.org </url>";
    assert_eq!(parse_homepage(single).as_deref(), Some("http://x.org"));
}

#[test]
fn refuses_missing_or_non_http_homepages() {
    assert_eq!(parse_homepage("<component/>"), None);
    assert_eq!(parse_homepage(r#"<url type="bugtracker">https://x</url>"#), None);
    assert_eq!(parse_homepage(r#"<url type="homepage">file:///etc/passwd</url>"#), None);
    assert_eq!(parse_homepage(r#"<url type="homepage">javascript:x</url>"#), None);
    assert_eq!(parse_homepage(r#"<url type="homepage">https://unterminated"#), None);
    assert_eq!(parse_homepage(r#"<urlset type="homepage">https://x</urlset>"#), None);
}

fn fixture(files: &[(&str, &str)]) -> (TempDir, Vec<PathBuf>) {
    let dir = TempDir::new().unwrap();
    let metainfo = dir.path().join("share/metainfo");
    let appdata = dir.path().join("share/appdata");
    std::fs::create_dir_all(&metainfo).unwrap();
    std::fs::create_dir_all(&appdata).unwrap();
    for (name, body) in files {
        let target = if name.contains("appdata") { &appdata } else { &metainfo };
        std::fs::write(target.join(name), body).unwrap();
    }
    let dirs = vec![metainfo, appdata];
    (dir, dirs)
}

#[test]
fn finds_the_metainfo_file_for_the_app_id() {
    let (_dir, dirs) = fixture(&[("org.example.Foo.metainfo.xml", METAINFO)]);
    assert_eq!(find_homepage("org.example.Foo", &dirs).as_deref(), Some("https://example.org/?a=1&b=2"));
    assert_eq!(find_homepage("org.example.Bar", &dirs), None);
}

#[test]
fn falls_back_to_appdata_files() {
    let (_dir, dirs) = fixture(&[("org.example.Old.appdata.xml", METAINFO)]);
    assert!(find_homepage("org.example.Old", &dirs).is_some());
}

#[test]
fn refuses_app_ids_that_could_leave_the_directory() {
    let (_dir, dirs) = fixture(&[("org.example.Foo.metainfo.xml", METAINFO)]);
    for id in ["", "../org.example.Foo", "a/b", ".hidden", "org example"] {
        assert_eq!(find_homepage(id, &dirs), None, "{id}");
    }
}

#[test]
fn metainfo_dirs_follow_xdg_data_dirs() {
    assert_eq!(
        metainfo_dirs_from(Some("/a:/b")),
        ["/a/metainfo", "/a/appdata", "/b/metainfo", "/b/appdata"].map(PathBuf::from)
    );
    let default = metainfo_dirs_from(None);
    assert_eq!(default, metainfo_dirs_from(Some("")));
    assert_eq!(default[2], PathBuf::from("/usr/share/metainfo"));
}
