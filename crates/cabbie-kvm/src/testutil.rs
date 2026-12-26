//! Test scratch directories and fixture proc trees.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A fresh directory under the system temp dir, removed on drop.
#[derive(Debug)]
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new(tag: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("cabbie-kvm-test-{}-{tag}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    pub fn join(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }

    /// Writes `contents` to `rel`, creating parent directories.
    pub fn write(&self, rel: &str, contents: &str) -> PathBuf {
        let path = self.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, contents).unwrap();
        path
    }

    /// Adds `<proc>/<pid>/cmdline` holding `argv`, NUL-separated and
    /// NUL-terminated as the kernel writes it.
    pub fn process(&self, proc: &str, pid: u32, argv: &[&str]) {
        let mut raw = Vec::new();
        for arg in argv {
            raw.extend_from_slice(arg.as_bytes());
            raw.push(0);
        }
        let dir = self.join(&format!("{proc}/{pid}"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("cmdline"), raw).unwrap();
    }

    /// Removes `<proc>/<pid>`, as when the process exits.
    pub fn exit(&self, proc: &str, pid: u32) {
        fs::remove_dir_all(self.join(&format!("{proc}/{pid}"))).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
