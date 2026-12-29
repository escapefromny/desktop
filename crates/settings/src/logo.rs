//! The user's own picture for the menu bar, in the skull's place. Settings
//! keeps a copy, so the picture stays when the file it came from goes.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};

/// Far more than an icon needs.
const MOST: u64 = 10 * 1024 * 1024;

/// Where the copy is kept.
pub fn dir() -> Option<PathBuf> {
    let absolute = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let data =
        absolute("XDG_DATA_HOME").or_else(|| Some(absolute("HOME")?.join(".local/share")))?;
    Some(data.join("escapefromny/logo"))
}

/// Copies the picture `from` into `dir`, and returns where it is now: under
/// a new name each time, so that the menu bar sees that it changed.
pub fn adopt(from: &Path, dir: &Path) -> Result<PathBuf> {
    let size = fs::metadata(from)
        .with_context(|| format!("cannot read {}", from.display()))?
        .len();
    if size > MOST {
        bail!("that picture is too big: the most is 10 MB");
    }
    let bytes = fs::read(from).with_context(|| format!("cannot read {}", from.display()))?;
    let Some(kind) = kind(&bytes) else {
        bail!("choose a PNG or SVG picture");
    };
    fs::create_dir_all(dir).with_context(|| format!("cannot make {}", dir.display()))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let to = dir.join(format!("{now}.{kind}"));
    fs::write(&to, bytes).with_context(|| format!("cannot write {}", to.display()))?;
    Ok(to)
}

/// Removes the copies in `dir` but `keep`.
pub fn tidy(dir: &Path, keep: Option<&Path>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if Some(entry.path().as_path()) != keep {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// By what is in it, whatever it is called.
fn kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    bytes.windows(4).any(|w| w == b"<svg").then_some("svg")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_stays_when_the_picture_goes() {
        let home = tempfile::tempdir().unwrap();
        let (from, dir) = (home.path().join("Mine.SVG"), home.path().join("a/logo"));
        fs::write(&from, "<?xml version='1.0'?><svg/>").unwrap();
        let first = adopt(&from, &dir).unwrap();
        fs::write(&from, b"\x89PNG\r\n\x1a\nrest").unwrap();
        let second = adopt(&from, &dir).unwrap();
        fs::remove_file(&from).unwrap();

        assert_ne!(first, second);
        assert_eq!(first.extension().unwrap(), "svg");
        assert_eq!(second.extension().unwrap(), "png", "by what is in it");
        tidy(&dir, Some(&second));
        assert!(!first.exists());
        assert_eq!(fs::read(&second).unwrap(), b"\x89PNG\r\n\x1a\nrest");
        tidy(&dir, None);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        tidy(&home.path().join("none"), None);
    }

    #[test]
    fn what_is_no_picture_is_refused_and_leaves_nothing() {
        let home = tempfile::tempdir().unwrap();
        let (from, dir) = (home.path().join("x.png"), home.path().join("logo"));
        let refused = || format!("{:#}", adopt(&from, &dir).unwrap_err());
        assert!(refused().contains("cannot read"));
        fs::write(&from, "text").unwrap();
        assert!(refused().contains("PNG or SVG"));
        fs::File::create(&from).unwrap().set_len(MOST + 1).unwrap();
        assert!(refused().contains("too big"));
        assert!(!dir.exists());
    }
}
