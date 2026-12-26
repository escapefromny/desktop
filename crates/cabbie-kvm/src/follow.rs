//! Reads a log's tail and follows it across rotation and truncation.
//!
//! [`Follower`] is driven by [`Follower::poll`]: the watcher thread calls it
//! whenever inotify reports activity in the log's directory, and on every
//! rescan tick as a safety net. Each poll reads what was appended since the
//! last one and checks the path:
//!
//! - **Rotation.** The path names a different file (the products rename
//!   the log to `<name>.1` and start a new one). The old file is read to its
//!   end first, then the new one from its start.
//! - **Removal.** The path is gone and not yet recreated; following waits.
//! - **Truncation.** The file is shorter than what was read; reading
//!   restarts from its start. A truncation that is refilled past the old
//!   length between two polls cannot be told from an append.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// How much of a log's end is read to rank it and derive the current state.
pub const TAIL_BYTES: u64 = 64 * 1024;

/// Reads the complete lines in the last `max` bytes of `file`, which is
/// `len` bytes long. Returns them and the offset just past the last newline.
/// A first line cut by the window and a last line without a newline are left
/// out.
pub fn read_tail(file: &mut File, len: u64, max: u64) -> io::Result<(Vec<String>, u64)> {
    let start = len.saturating_sub(max);
    file.seek(SeekFrom::Start(start))?;
    let mut buf = Vec::new();
    file.take(len - start).read_to_end(&mut buf)?;
    let Some(last_newline) = buf.iter().rposition(|&b| b == b'\n') else {
        return Ok((Vec::new(), start));
    };
    let mut body = &buf[..last_newline];
    if start > 0 {
        body = match body.iter().position(|&b| b == b'\n') {
            Some(i) => &body[i + 1..],
            None => &[],
        };
    }
    let lines = if body.is_empty() {
        Vec::new()
    } else {
        body.split(|&b| b == b'\n').map(decode).collect()
    };
    Ok((lines, start + last_newline as u64 + 1))
}

fn decode(line: &[u8]) -> String {
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    String::from_utf8_lossy(line).into_owned()
}

/// Follows one log path.
#[derive(Debug)]
pub struct Follower {
    path: PathBuf,
    file: File,
    id: (u64, u64),
    pos: u64,
    partial: Vec<u8>,
}

impl Follower {
    /// Opens `path` and returns a follower positioned after its last
    /// complete line, plus the complete lines of its tail.
    pub fn attach(path: &Path) -> io::Result<(Follower, Vec<String>)> {
        let mut file = File::open(path)?;
        let meta = file.metadata()?;
        let (tail, pos) = read_tail(&mut file, meta.len(), TAIL_BYTES)?;
        let follower = Follower {
            path: path.to_path_buf(),
            file,
            id: (meta.dev(), meta.ino()),
            pos,
            partial: Vec::new(),
        };
        Ok((follower, tail))
    }

    /// The followed path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the complete lines written since the last poll.
    pub fn poll(&mut self) -> io::Result<Vec<String>> {
        let mut lines = self.drain()?;
        let meta = match fs::metadata(&self.path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(lines),
            other => other?,
        };
        if (meta.dev(), meta.ino()) != self.id {
            if !self.partial.is_empty() {
                lines.push(decode(&std::mem::take(&mut self.partial)));
            }
            let file = match File::open(&self.path) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(lines),
                other => other?,
            };
            let meta = file.metadata()?;
            self.file = file;
            self.id = (meta.dev(), meta.ino());
            self.pos = 0;
            lines.extend(self.drain()?);
        } else if meta.len() < self.pos {
            self.pos = 0;
            self.partial.clear();
            lines.extend(self.drain()?);
        }
        Ok(lines)
    }

    /// Reads the current file from `pos` to its end.
    fn drain(&mut self) -> io::Result<Vec<String>> {
        self.file.seek(SeekFrom::Start(self.pos))?;
        let mut buf = std::mem::take(&mut self.partial);
        let before = buf.len();
        let read = self.file.read_to_end(&mut buf)?;
        debug_assert_eq!(buf.len() - before, read);
        self.pos += read as u64;
        let mut lines = Vec::new();
        let mut rest = &buf[..];
        while let Some(i) = rest.iter().position(|&b| b == b'\n') {
            lines.push(decode(&rest[..i]));
            rest = &rest[i + 1..];
        }
        self.partial = rest.to_vec();
        Ok(lines)
    }
}

#[cfg(test)]
#[path = "follow_tests.rs"]
mod tests;
