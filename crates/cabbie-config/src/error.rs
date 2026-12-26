//! Config errors, each naming a file and, when it has one, a line and column.

#[cfg(test)]
mod tests;

use std::fmt;
use std::path::{Path, PathBuf};

/// A 1-based line and column. Columns count characters, not bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Location {
    pub line: usize,
    pub column: usize,
}

impl Location {
    /// The location of byte `offset` in `text`. An offset past the end, or
    /// inside a character, is moved back to the nearest character start.
    pub fn of(text: &str, offset: usize) -> Location {
        let mut offset = offset.min(text.len());
        while !text.is_char_boundary(offset) {
            offset -= 1;
        }
        let before = &text[..offset];
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        Location {
            line: before.matches('\n').count() + 1,
            column: before[line_start..].chars().count() + 1,
        }
    }
}

/// One config error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    path: PathBuf,
    location: Option<Location>,
    reason: String,
}

impl Error {
    /// An error at byte `offset` of `text`, the contents of `path`.
    pub(crate) fn at(path: &Path, text: &str, offset: usize, reason: impl Into<String>) -> Error {
        Error {
            path: path.to_path_buf(),
            location: Some(Location::of(text, offset)),
            reason: reason.into(),
        }
    }

    /// An error about the whole file, such as one that cannot be read.
    pub(crate) fn file(path: &Path, reason: impl Into<String>) -> Error {
        Error {
            path: path.to_path_buf(),
            location: None,
            reason: reason.into(),
        }
    }

    /// An error at a known location in `path`.
    pub(crate) fn located(path: &Path, location: Location, reason: impl Into<String>) -> Error {
        Error {
            path: path.to_path_buf(),
            location: Some(location),
            reason: reason.into(),
        }
    }

    /// The file the error is in.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Where in the file, or `None` for an error about the whole file.
    pub fn location(&self) -> Option<Location> {
        self.location
    }

    /// What is wrong.
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

impl fmt::Display for Error {
    /// `path:line:column: reason`, or `path: reason` without a location.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:", self.path.display())?;
        if let Some(Location { line, column }) = self.location {
            write!(f, "{line}:{column}:")?;
        }
        write!(f, " {}", self.reason)
    }
}

impl std::error::Error for Error {}

/// Every error found in one load, in a deterministic order: files in load
/// order, and errors within a file by position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Errors(Vec<Error>);

impl Errors {
    /// Wraps a non-empty list. Returns `None` for an empty one.
    pub(crate) fn new(errors: Vec<Error>) -> Option<Errors> {
        (!errors.is_empty()).then_some(Errors(errors))
    }

    /// The errors, in order.
    pub fn iter(&self) -> std::slice::Iter<'_, Error> {
        self.0.iter()
    }

    /// The number of errors; never zero.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Always false: an `Errors` holds at least one error.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The first error, for a one-line summary such as a notification.
    pub fn first(&self) -> &Error {
        &self.0[0]
    }

    /// The errors as a vector.
    pub fn into_vec(self) -> Vec<Error> {
        self.0
    }
}

impl<'a> IntoIterator for &'a Errors {
    type Item = &'a Error;
    type IntoIter = std::slice::Iter<'a, Error>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl fmt::Display for Errors {
    /// One error per line.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, e) in self.0.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            write!(f, "{e}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Errors {}

/// Collects errors for one file by byte offset, then sorts them by position.
#[derive(Debug)]
pub(crate) struct Diag<'s> {
    pub(crate) path: &'s Path,
    pub(crate) text: &'s str,
    found: Vec<(usize, String)>,
}

impl<'s> Diag<'s> {
    pub(crate) fn new(path: &'s Path, text: &'s str) -> Self {
        Diag {
            path,
            text,
            found: Vec::new(),
        }
    }

    /// Records an error at byte `offset`.
    pub(crate) fn error(&mut self, offset: usize, reason: impl Into<String>) {
        self.found.push((offset, reason.into()));
    }

    /// The errors, sorted by position; errors at the same position keep the
    /// order they were found in.
    pub(crate) fn finish(mut self) -> Vec<Error> {
        self.found.sort_by_key(|&(offset, _)| offset);
        self.found.dedup();
        self.found
            .into_iter()
            .map(|(offset, reason)| Error::at(self.path, self.text, offset, reason))
            .collect()
    }
}
