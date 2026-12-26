//! A harvest that runs until the test ends it, so a FocusChanged for its
//! app takes `FOCUS_WAIT` (500 ms) and gives step 5, and its MenusChanged
//! (a late harvest) comes when the test says.
//!
//! The app's desktop file, in snake's `~/.local/share/applications`,
//! names a tiny file with an ELF header as its binary. The harvest reads
//! H1's cache entry for that binary first, and the entry is a FIFO: the
//! read blocks, on the harvest's own thread, until `release` writes it.
//! What it writes is not a cache file, and the binary is not a real ELF,
//! so the harvest then ends with no draft. The cache file name below must
//! match `harvest::cache::cache_path`; if it ever does not, `release`
//! panics (nothing has the FIFO open for reading).

use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub struct SlowHarvest {
    fifo: PathBuf,
}

impl SlowHarvest {
    /// Sets up the slow harvest of `app_id` under snake's `home`.
    pub fn install(home: &Path, app_id: &str) -> SlowHarvest {
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let binary = bin.join("slow-app");
        let mut elf = b"\x7fELF".to_vec();
        elf.resize(64, 0);
        std::fs::write(&binary, elf).unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        let binary = binary.canonicalize().unwrap();
        let apps = home.join(".local/share/applications");
        std::fs::create_dir_all(&apps).unwrap();
        let desktop = format!("[Desktop Entry]\nType=Application\nName=Slow\nExec={}\n", binary.display());
        std::fs::write(apps.join(format!("{app_id}.desktop")), desktop).unwrap();
        let fifo = cache_path(&home.join(".cache/escapefromny"), &binary, app_id);
        std::fs::create_dir_all(fifo.parent().unwrap()).unwrap();
        let c = std::ffi::CString::new(fifo.as_os_str().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0, "mkfifo {}", fifo.display());
        SlowHarvest { fifo }
    }

    /// Ends the harvest: its blocked read of the cache entry returns.
    /// Panics if the harvest is not reading it.
    pub fn release(&self) {
        let mut w = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&self.fifo)
            .unwrap_or_else(|e| panic!("the harvest is not reading {}: {e}", self.fifo.display()));
        w.write_all(b"{}").unwrap();
    }
}

/// `harvest::cache::cache_path`, which the tests cannot call (snake has
/// no library target).
fn cache_path(dir: &Path, binary: &Path, app_id: &str) -> PathBuf {
    let key = format!("{}\0{}", binary.display(), app_id);
    let hash = key.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    let readable: String = binary
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    let readable = readable.trim_start_matches('_');
    let readable = &readable[readable.len().saturating_sub(60)..];
    dir.join("harvest").join(format!("{readable}-{hash:016x}.json"))
}

/// FocusChanged for window `window_id` of `app_id` (as `World::focus`),
/// on a thread: a slow one runs while the test goes on.
pub fn focus_in_background(w: &super::World, app_id: &str, window_id: u32) -> std::thread::JoinHandle<String> {
    let (c, app_id, title) = (w.client.clone(), app_id.to_string(), w.frame(window_id).title.clone());
    std::thread::spawn(move || {
        let body = (app_id.as_str(), title.as_str(), window_id, std::process::id(), "", "", "", "", "");
        super::call(&c, "FocusChanged", &body)
    })
}
