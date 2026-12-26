//! Shared fixtures for the harvester's tests (unit tests include this file
//! by path; the CLI integration test uses it as a module).
#![allow(dead_code)]

pub mod elf_writer;
pub mod gvdb_writer;
pub mod hostile;

pub use elf_writer::ElfBuilder;
pub use gvdb_writer::GResourceBuilder;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// A fixture `.ui` file from `tests/fixtures/harvest/`.
pub fn fixture(name: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/harvest").join(name);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// A bundle with the menus fixture (compressed) and the Adw shortcuts
/// fixture (plain), under `/com/example/App/`.
pub fn app_bundle() -> Vec<u8> {
    GResourceBuilder::new()
        .compressed("/com/example/App/ui/window.ui", fixture("menus.ui").as_bytes())
        .file("/com/example/App/shortcuts-dialog.ui", fixture("shortcuts-adw.ui").as_bytes())
        .file("/com/example/App/style.css", b"window {}")
        .build()
}

/// A fake app ELF: a `.gresource.app` section holding [`app_bundle`],
/// a build-id, and an inline template in `.rodata`.
pub fn app_elf(build_id: &[u8]) -> Vec<u8> {
    let mut rodata = b"\0some strings\0".to_vec();
    rodata.extend_from_slice(fixture("template.ui").as_bytes());
    rodata.push(0);
    ElfBuilder::new()
        .section(".text", &[0x1f, 0x20, 0x03, 0xd5])
        .section(".rodata", &rodata)
        .section(".gresource.app", &app_bundle())
        .build_id(build_id)
        .build()
}

pub fn write_exe(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// `<root>/share/applications/<id>.desktop` with the given body.
pub fn write_desktop(root: &Path, id: &str, body: &str) -> PathBuf {
    let p = root.join("share/applications").join(format!("{id}.desktop"));
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, body).unwrap();
    p
}

/// A complete fixture app: `<root>/bin/exampleapp` and its desktop file
/// `com.example.App.desktop` (Exec with env, arguments and a field code).
pub fn write_app(root: &Path) -> PathBuf {
    write_exe(&root.join("bin/exampleapp"), &app_elf(&[0xab, 0xcd, 0xef, 0x01]));
    write_desktop(
        root,
        "com.example.App",
        "[Desktop Entry]\nName=Example\nExec=env FOO=1 exampleapp --new-window %U\nType=Application\n\n\
         [Desktop Action new]\nExec=other-binary\n",
    )
}
