use super::support::{app_bundle, app_elf, fixture, ElfBuilder, GResourceBuilder};
use crate::harvest::model::ResourceOrigin;
use crate::harvest::external::gresource_paths;
use crate::harvest::scan::{scan, ScanDirs, ScanResult, MAX_INLINE};
use std::path::{Path, PathBuf};

fn run(data: &[u8]) -> ScanResult {
    scan(Path::new("/fixture/bin/app"), data, None, &ScanDirs::default())
}

fn origins(r: &ScanResult) -> Vec<ResourceOrigin> {
    r.docs.iter().map(|d| d.provenance.origin.clone()).collect()
}

#[test]
fn elf_section_entries_and_inline_template_are_found_once() {
    let data = app_elf(&[1, 2, 3, 4]);
    let r = run(&data);
    assert_eq!(r.build_id.as_deref(), Some("01020304"));
    let sec = |res: &str| ResourceOrigin::ElfSection { section: ".gresource.app".into(), resource: res.into() };
    let o = origins(&r);
    assert_eq!(o.len(), 3, "{o:?}");
    assert!(o.contains(&sec("/com/example/App/ui/window.ui")), "compressed entry");
    assert!(o.contains(&sec("/com/example/App/shortcuts-dialog.ui")));
    assert!(o.iter().any(|x| matches!(x, ResourceOrigin::Inline { .. })));
    let window = r.docs.iter().find(|d| d.provenance.origin == sec("/com/example/App/ui/window.ui")).unwrap();
    assert_eq!(window.text, fixture("menus.ui"));
    let inline = r.docs.iter().find(|d| matches!(d.provenance.origin, ResourceOrigin::Inline { .. })).unwrap();
    assert!(inline.text.starts_with("<interface>") && inline.text.ends_with("</interface>"));
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

/// Bytes like a Rust binary: strings with false "GVariant" hits, then a
/// bundle at an odd offset (include_bytes! does not align), then more.
fn blob_binary(shift: usize) -> (Vec<u8>, usize) {
    let mut d = b"\x00\x01core::panicking\0GVariant type string is invalid\0GVariant\0\0\0\0\xff\xff".to_vec();
    d.extend(std::iter::repeat_n(0x5a, shift));
    let at = d.len();
    d.extend_from_slice(&app_bundle());
    d.extend_from_slice(b"\0more rodata GVariantGVariant\0");
    (d, at)
}

#[test]
fn an_unaligned_embedded_blob_is_found_and_false_magic_is_ignored() {
    for shift in 0..8 {
        let (data, at) = blob_binary(shift);
        let r = run(&data);
        let o = origins(&r);
        assert_eq!(o.len(), 2, "shift {shift}: {o:?}");
        for x in &o {
            match x {
                ResourceOrigin::EmbeddedBlob { offset, .. } => assert_eq!(*offset, at as u64),
                other => panic!("unexpected {other:?}"),
            }
        }
        assert_eq!(r.build_id, None);
    }
}

#[test]
fn a_truncated_blob_is_not_accepted() {
    let (data, at) = blob_binary(1);
    let bundle_len = app_bundle().len();
    let cut = &data[..at + bundle_len - 3];
    let r = run(cut);
    assert!(!origins(&r).iter().any(|o| matches!(o, ResourceOrigin::EmbeddedBlob { .. })));
    // The plain (uncompressed) shortcuts document is still visible inline.
    assert!(origins(&r).iter().all(|o| matches!(o, ResourceOrigin::Inline { .. })));
}

#[test]
fn bad_sections_and_entries_become_warnings() {
    let bad_zlib = {
        let mut b = GResourceBuilder::new().compressed("/a/x.ui", b"<interface/>").file("/a/y.ui", b"<interface/>").build();
        // Corrupt the zlib header of the compressed value (it follows its key "x.ui").
        let pos = b.windows(4).position(|w| w == b"x.ui").unwrap();
        let v = (pos + 4).next_multiple_of(8) + 8;
        b[v] = 0;
        b
    };
    let not_utf8 = GResourceBuilder::new().file("/a/z.ui", &[0xff, 0xfe, b'<']).build();
    let data = ElfBuilder::new()
        .section(".gresource.bad", b"GVariant but not really a bundle")
        .section(".gresource.zlib", &bad_zlib)
        .section(".gresource.utf", &not_utf8)
        .build();
    let r = run(&data);
    let res: Vec<String> = r.docs.iter().map(|d| d.provenance.describe()).collect();
    assert_eq!(res, ["/fixture/bin/app [.gresource.zlib] /a/y.ui"]);
    assert_eq!(r.warnings.len(), 3, "{:?}", r.warnings);
    assert!(r.warnings[0].contains(".gresource.bad"));
    assert!(r.warnings[1].contains("/a/x.ui") && r.warnings[1].contains("zlib"));
    assert!(r.warnings[2].contains("/a/z.ui") && r.warnings[2].contains("not UTF-8"));
}

#[test]
fn gresource_path_strings() {
    let data = b"\0.gresource.editor\0/usr/share/app/app.gresource\0rel/x.gresource\0/a/b.gresourcex\0/.gresource\0\
/opt/My-App_2/data+x.gresource\0/usr/share/app/app.gresource\0";
    let got = gresource_paths(data);
    assert_eq!(got, [PathBuf::from("/opt/My-App_2/data+x.gresource"), PathBuf::from("/usr/share/app/app.gresource")]);
    assert!(gresource_paths(b".gresource").is_empty());
    assert!(gresource_paths(b"").is_empty());
}

#[test]
fn external_bundles_named_in_the_binary_and_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let named = root.join("named/app.gresource");
    std::fs::create_dir_all(named.parent().unwrap()).unwrap();
    std::fs::write(&named, GResourceBuilder::new().file("/n/a.ui", b"<interface/>").build()).unwrap();
    let share = root.join("share");
    std::fs::create_dir_all(share.join("app")).unwrap();
    std::fs::create_dir_all(share.join("com.example.App")).unwrap();
    std::fs::write(share.join("app/extra.gresource"), GResourceBuilder::new().file("/b/b.ui", b"<interface/>").build()).unwrap();
    std::fs::write(share.join("app/notes.txt"), b"x").unwrap();
    std::fs::write(share.join("com.example.App/broken.gresource"), b"GVariant\0\0\0\0").unwrap();
    std::os::unix::fs::symlink(&named, share.join("com.example.App/again.gresource")).unwrap();
    let mut data = b"\0".to_vec();
    data.extend_from_slice(named.to_str().unwrap().as_bytes());
    data.extend_from_slice(b"\0/nonexistent/dir/x.gresource\0");
    let dirs = ScanDirs { lib_dirs: vec![], data_dirs: vec![share.clone()] };
    let r = scan(&root.join("bin/app"), &data, Some("com.example.App"), &dirs);
    let got: Vec<(PathBuf, ResourceOrigin)> = r.docs.iter().map(|d| (d.provenance.file.clone(), d.provenance.origin.clone())).collect();
    let ext = |r: &str| ResourceOrigin::ExternalFile { resource: r.into() };
    assert_eq!(got, [(named.clone(), ext("/n/a.ui")), (share.join("app/extra.gresource"), ext("/b/b.ui"))]);
    assert_eq!(r.files, [named, share.join("app/extra.gresource"), share.join("com.example.App/broken.gresource")]);
    assert_eq!(r.warnings.len(), 1);
    assert!(r.warnings[0].contains("broken.gresource"));
}

#[test]
fn inline_documents_and_their_limits() {
    let mut d = b"<interfaces>not this</interfaces>\0".to_vec();
    let first = d.len();
    d.extend_from_slice(b"<interface>\n<menu id=\"a\"/></interface>\0");
    let second = d.len();
    d.extend_from_slice(b"<interface domain=\"x\"><menu id=\"b\"/></interface>");
    d.extend_from_slice(b"\0<interface>with a\0nul</interface>\0<interface>\xff\xfe</interface>\0<interface>unterminated");
    let r = run(&d);
    let offs: Vec<ResourceOrigin> = origins(&r);
    assert_eq!(offs, [ResourceOrigin::Inline { offset: first as u64 }, ResourceOrigin::Inline { offset: second as u64 }]);
    let mut big = b"<interface>".to_vec();
    big.extend(std::iter::repeat_n(b'x', MAX_INLINE));
    big.extend_from_slice(b"</interface>");
    assert!(run(&big).docs.is_empty(), "over 1 MiB");
}

#[test]
fn private_library_sections_are_read_and_toolkit_ones_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let libdir = dir.path().join("lib");
    std::fs::create_dir_all(&libdir).unwrap();
    let res = |p: &str| GResourceBuilder::new().file(p, b"<interface/>").build();
    std::fs::write(libdir.join("libappview.so.5"), ElfBuilder::new().section(".gresource.view", &res("/v/view.ui")).build()).unwrap();
    std::fs::write(libdir.join("libgtk-4.so.1"), ElfBuilder::new().section(".gresource.gtk", &res("/gtk/menus.ui")).build()).unwrap();
    std::fs::write(libdir.join("libbroken.so"), b"\x7fELF but short").unwrap();
    let bin = ElfBuilder::new().needed("libappview.so.5").needed("libgtk-4.so.1").needed("libbroken.so").build();
    let r = scan(Path::new("/fixture/bin/app"), &bin, None, &ScanDirs { lib_dirs: vec![libdir.clone()], data_dirs: vec![] });
    let got: Vec<String> = r.docs.iter().map(|d| d.provenance.describe()).collect();
    assert_eq!(got, [format!("{} [.gresource.view] /v/view.ui", libdir.join("libappview.so.5").display())]);
    assert_eq!(r.files, [libdir.join("libappview.so.5")], "libbroken has no .gresource section");
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

#[test]
fn empty_and_random_input_yield_nothing() {
    assert!(run(b"").docs.is_empty());
    let noise: Vec<u8> = (0..20_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    let r = run(&noise);
    assert!(r.docs.is_empty() && r.warnings.is_empty());
}
