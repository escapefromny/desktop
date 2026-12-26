//! GResource entries on top of GVDB: each value is a GVariant of type `v`
//! holding `(uuay)` = (uncompressed size, flags, data). Entries with the
//! compressed flag hold a zlib stream, inflated here with miniz_oxide.

use super::counters::decoded;
use super::gvdb::Gvdb;

/// `G_RESOURCE_FLAGS_COMPRESSED`.
pub const FLAG_COMPRESSED: u32 = 1;
/// Largest entry we inflate; a `.ui` file is far smaller.
pub const MAX_ENTRY_SIZE: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryError(pub String);

/// How far back from a value's end its type string is looked for.
const MAX_TYPE_LEN: usize = 64;

/// The parts of one serialized value: (recorded size, flags, data).
/// Looks only at the value's two ends, so a huge value that fails costs
/// nothing to reject.
fn parts(value: &[u8]) -> Result<(usize, u32, &[u8]), EntryError> {
    // A serialized `v` is the child's bytes, a NUL, then its type string.
    let Some(body) = value.strip_suffix(b"\0(uuay)") else {
        let tail = &value[value.len().saturating_sub(MAX_TYPE_LEN)..];
        let nul = tail.iter().rposition(|b| *b == 0).ok_or_else(|| EntryError("value has no type".into()))?;
        let vtype = String::from_utf8_lossy(&tail[nul + 1..]);
        return Err(EntryError(format!("value type {vtype:?} is not (uuay)")));
    };
    if body.len() < 8 {
        return Err(EntryError("value too short".into()));
    }
    let size = u32::from_le_bytes([body[0], body[1], body[2], body[3]]) as usize;
    let flags = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
    Ok((size, flags, &body[8..]))
}

/// The entry's size as recorded (what [`decode_value`] would allocate),
/// without decoding it.
pub fn declared_size(value: &[u8]) -> Result<usize, EntryError> {
    parts(value).map(|(size, _, _)| size)
}

/// Decode one serialized value into the entry's bytes.
pub fn decode_value(value: &[u8]) -> Result<Vec<u8>, EntryError> {
    let (size, flags, data) = parts(value)?;
    if flags & FLAG_COMPRESSED == 0 {
        // glib-compile-resources stores a trailing NUL after the data; the
        // recorded size excludes it.
        if size > data.len() {
            return Err(EntryError(format!("entry claims {size} bytes, has {}", data.len())));
        }
        decoded(size);
        return Ok(data[..size].to_vec());
    }
    if size > MAX_ENTRY_SIZE {
        return Err(EntryError(format!("compressed entry too large ({size} bytes)")));
    }
    let out = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, size).map_err(|e| {
        decoded(e.output.len());
        EntryError(format!("zlib: {:?}", e.status))
    })?;
    decoded(out.len());
    if out.len() != size {
        return Err(EntryError(format!("inflated {} bytes, expected {size}", out.len())));
    }
    Ok(out)
}

/// Look one path up and decode it.
#[allow(dead_code)] // API for later items (and the tests); the scan lists instead.
pub fn lookup(db: &Gvdb<'_>, path: &str) -> Option<Result<Vec<u8>, EntryError>> {
    db.lookup(path).map(decode_value)
}
