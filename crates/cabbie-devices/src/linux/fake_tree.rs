//! A fake `/sys` and `/dev` tree in a temporary directory, laid out the
//! way the kernel lays them out, for testing the sysfs reader and the open
//! guard without touching any real device. The `dev/input/eventN` entries
//! are plain files, never device nodes.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::facts::DeviceFacts;
use crate::linux::sysfs::Roots;

/// A temporary tree, removed on drop.
#[derive(Debug)]
pub struct FakeTree {
    pub root: PathBuf,
}

static NEXT: AtomicU32 = AtomicU32::new(0);

fn bitmap<const N: usize>(bits: &crate::facts::Bits<N>) -> String {
    let mut words = vec![0u64; N];
    for code in bits.iter() {
        words[usize::from(code) / 64] |= 1 << (code % 64);
    }
    let last = words.iter().rposition(|&w| w != 0).unwrap_or(0);
    let text: Vec<String> = words[..=last]
        .iter()
        .rev()
        .map(|w| format!("{w:x}"))
        .collect();
    text.join(" ") + "\n"
}

impl FakeTree {
    pub fn new(tag: &str) -> FakeTree {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("cabbie-fake-tree-{}-{tag}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("sys/class/input")).unwrap();
        fs::create_dir_all(root.join("dev/input")).unwrap();
        FakeTree { root }
    }

    pub fn roots(&self) -> Roots {
        Roots {
            sys: self.root.join("sys"),
            dev: self.root.join("dev"),
        }
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Adds `event` with these facts: the input device directory at the
    /// facts' devpath, its `eventN` child, the class link and the `device`
    /// link, a plain-file `dev/input/eventN`, and a by-id link for each of
    /// the facts' by-id paths.
    pub fn add(&self, event: &str, f: &DeviceFacts) {
        let input = self
            .root
            .join("sys")
            .join(f.devpath.trim_start_matches('/'));
        let event_dir = input.join(event);
        fs::create_dir_all(&event_dir).unwrap();
        Self::write(&input.join("name"), &format!("{}\n", f.name));
        Self::write(&input.join("phys"), &format!("{}\n", f.phys));
        Self::write(&input.join("uniq"), &format!("{}\n", f.uniq));
        for (file, v) in [
            ("bustype", f.bus),
            ("vendor", f.vendor),
            ("product", f.product),
            ("version", f.version),
        ] {
            Self::write(&input.join("id").join(file), &format!("{v:04x}\n"));
        }
        let caps = input.join("capabilities");
        Self::write(&caps.join("ev"), &bitmap(&f.caps.ev));
        Self::write(&caps.join("key"), &bitmap(&f.caps.key));
        Self::write(&caps.join("rel"), &bitmap(&f.caps.rel));
        Self::write(&caps.join("abs"), &bitmap(&f.caps.abs));
        Self::write(&caps.join("led"), &bitmap(&f.caps.led));
        symlink(&input, event_dir.join("device")).unwrap();
        symlink(&event_dir, self.root.join("sys/class/input").join(event)).unwrap();
        Self::write(&self.root.join("dev/input").join(event), "");
        for link in &f.by_id {
            let name = link.rsplit('/').next().unwrap();
            let dir = self.root.join("dev/input/by-id");
            fs::create_dir_all(&dir).unwrap();
            symlink(format!("../{event}"), dir.join(name)).unwrap();
        }
    }

    /// Replaces one sysfs attribute of `event`'s input device, relative to
    /// its directory (`name`, `id/vendor`, `capabilities/key`, …).
    pub fn set(&self, event: &str, attr: &str, text: &str) {
        let dir = self.root.join("sys/class/input").join(event).join("device");
        Self::write(&dir.join(attr), text);
    }

    /// Removes one sysfs attribute of `event`'s input device.
    pub fn remove(&self, event: &str, attr: &str) {
        let dir = self.root.join("sys/class/input").join(event).join("device");
        fs::remove_file(dir.join(attr)).unwrap();
    }
}

impl Drop for FakeTree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
