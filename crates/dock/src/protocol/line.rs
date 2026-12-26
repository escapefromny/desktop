//! Lines: read with a cap, then checked up to "a JSON object with a type".
use std::io::{self, BufRead};

use serde_json::{Map, Value};

use super::error::{DecodeError, Reject};
use super::{MAX_DEPTH, MAX_LINE_BYTES};

/// What [`LineReader::next_line`] found.
#[derive(Debug, PartialEq, Eq)]
pub enum Next<'a> {
    /// A whole line, without its `\n`.
    Line(&'a [u8]),
    /// A line longer than the cap; it was skipped to its `\n` without being
    /// kept.
    TooLong,
    /// The stream ended. A last line without its `\n` is incomplete and is
    /// dropped.
    End,
}

/// Splits a stream into lines and never holds more than `max` bytes: a line
/// past the cap is dropped as it comes, not gathered.
#[derive(Debug)]
pub struct LineReader<R> {
    inner: R,
    max: usize,
    buf: Vec<u8>,
    /// The line being read is already too long: drop it up to its `\n`.
    skipping: bool,
    /// `buf` holds the line returned last time.
    returned: bool,
}

impl<R: BufRead> LineReader<R> {
    pub fn new(inner: R) -> LineReader<R> {
        LineReader::with_max(inner, MAX_LINE_BYTES)
    }

    pub fn with_max(inner: R, max: usize) -> LineReader<R> {
        LineReader {
            inner,
            max,
            buf: Vec::new(),
            skipping: false,
            returned: false,
        }
    }

    /// What it holds now, for the tests that check a skipped line is let go.
    #[cfg(test)]
    pub(crate) fn held(&self) -> usize {
        self.buf.capacity()
    }

    /// The next line. An I/O error leaves the line read so far in place, so
    /// calling again carries on (an interrupted read is retried here).
    pub fn next_line(&mut self) -> io::Result<Next<'_>> {
        if self.returned {
            self.buf.clear();
            self.returned = false;
        }
        loop {
            let chunk = match self.inner.fill_buf() {
                Ok(chunk) => chunk,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            if chunk.is_empty() {
                self.buf.clear();
                self.skipping = false;
                return Ok(Next::End);
            }
            let (part, used, ended) = match chunk.iter().position(|&b| b == b'\n') {
                Some(i) => (&chunk[..i], i + 1, true),
                None => (chunk, chunk.len(), false),
            };
            if !self.skipping && self.buf.len() + part.len() <= self.max {
                self.buf.extend_from_slice(part);
            } else {
                self.skipping = true;
                self.buf.clear();
            }
            self.inner.consume(used);
            if ended {
                if std::mem::take(&mut self.skipping) {
                    return Ok(Next::TooLong);
                }
                self.returned = true;
                return Ok(Next::Line(&self.buf));
            }
        }
    }
}

/// The deepest nesting of `[` and `{` outside strings, counted on the raw
/// bytes so that a line too deep for the parser is never parsed. Brackets
/// that never close count all the same.
pub fn depth(line: &[u8]) -> usize {
    let (mut deepest, mut now) = (0usize, 0usize);
    let (mut in_string, mut escaped) = (false, false);
    for &b in line {
        if in_string {
            match b {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'[' | b'{' => {
                now += 1;
                deepest = deepest.max(now);
            }
            b']' | b'}' => now = now.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}

fn kind_of(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

/// A line as far as the object it holds: the checks every message shares.
pub(crate) fn parse_line(line: &[u8]) -> Result<Map<String, Value>, DecodeError> {
    if line.len() > MAX_LINE_BYTES {
        let detail = format!("{} bytes, more than {MAX_LINE_BYTES}", line.len());
        return Err(DecodeError::new(Reject::TooLong, detail));
    }
    let text = std::str::from_utf8(line).map_err(|e| {
        DecodeError::new(
            Reject::NotUtf8,
            format!("invalid UTF-8 after byte {}", e.valid_up_to()),
        )
    })?;
    let deep = depth(line);
    if deep > MAX_DEPTH {
        let detail = format!("nested {deep} deep, more than {MAX_DEPTH}");
        return Err(DecodeError::new(Reject::TooDeep, detail));
    }
    match serde_json::from_str(text) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(other) => Err(DecodeError::new(
            Reject::NotObject,
            format!("got {}", kind_of(&other)),
        )),
        Err(e) => Err(DecodeError::new(Reject::BadJson, e.to_string())),
    }
}

/// The message's `type`.
pub(crate) fn message_type(map: &Map<String, Value>) -> Result<&str, DecodeError> {
    match map.get("type") {
        Some(Value::String(t)) => Ok(t),
        Some(other) => Err(DecodeError::new(
            Reject::NoType,
            format!("type is {}", kind_of(other)),
        )),
        None => Err(DecodeError::new(Reject::NoType, "no type")),
    }
}

/// How much of an unknown `type` its error shows, in bytes: more than any
/// type either direction has, and short beside the excerpt of the line a
/// rejection is logged with, which shows the type too.
const TYPE_SHOWN: usize = 64;

/// The error for a message `t` that `direction` does not have. `t` is
/// from the other end, of any length up to the line's: it is cut.
pub(crate) fn unknown_type(t: &str, direction: &str) -> DecodeError {
    let shown = crate::log::shown_to(t, TYPE_SHOWN);
    DecodeError::new(
        Reject::UnknownType,
        format!("{direction} has no message {shown}"),
    )
}

/// Serializes `value`, then decodes it as the other end would, so nothing is
/// sent that it would reject.
pub(crate) fn checked<T>(
    value: &Value,
    decode: impl FnOnce(&[u8]) -> Result<T, DecodeError>,
) -> Result<String, super::EncodeError> {
    let text = value.to_string();
    decode(text.as_bytes()).map_err(super::EncodeError)?;
    Ok(text)
}

/// `fields` (an object) with `"type": name`.
pub(crate) fn with_type(name: &str, fields: Value) -> Value {
    let mut map = match fields {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    map.insert("type".into(), name.into());
    Value::Object(map)
}
