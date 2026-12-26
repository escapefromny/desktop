//! Synthetic IDs, and matching `[devices]` rules against a device
//! (keys.md, Devices).
//!
//! A synthetic ID is `b<bus>:v<vendor>:p<product>:e<version>:n<name-hash>`,
//! optionally followed by `@<phys>`. Each field is lower-case hex: the four
//! IDs as four digits, the name hash as eight. The name hash is the 32-bit
//! FNV-1a hash of the name's UTF-8 bytes, so two devices with the same IDs
//! but different names get different IDs.

use std::fmt;

use cabbie_config::DeviceMatch;

use crate::facts::DeviceFacts;

/// The 32-bit FNV-1a hash of `name`.
pub fn name_hash(name: &str) -> u32 {
    name.bytes().fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// The device's synthetic ID without `@<phys>`.
pub fn synthetic_id(facts: &DeviceFacts) -> String {
    format!(
        "b{:04x}:v{:04x}:p{:04x}:e{:04x}:n{:08x}",
        facts.bus,
        facts.vendor,
        facts.product,
        facts.version,
        name_hash(&facts.name)
    )
}

/// The device's synthetic ID with `@<phys>`, or without when phys is empty.
pub fn synthetic_id_with_phys(facts: &DeviceFacts) -> String {
    let id = synthetic_id(facts);
    if facts.phys.is_empty() {
        id
    } else {
        format!("{id}@{}", facts.phys)
    }
}

/// The five numeric fields of a synthetic ID, and its phys part.
fn parse_id(id: &str) -> Option<([u32; 5], Option<&str>)> {
    let (fields, phys) = match id.split_once('@') {
        Some((f, p)) => (f, Some(p)),
        None => (id, None),
    };
    let mut out = [0u32; 5];
    let mut parts = fields.split(':');
    for (slot, tag) in out.iter_mut().zip(['b', 'v', 'p', 'e', 'n']) {
        let hex = parts.next()?.strip_prefix(tag)?;
        if hex.is_empty() {
            return None;
        }
        *slot = u32::from_str_radix(hex, 16).ok()?;
    }
    if parts.next().is_some() || phys == Some("") {
        return None;
    }
    Some((out, phys))
}

/// Reports whether the rule ID `rule` names `facts`. Fields compare as
/// numbers, so `b3` and `B0003` both match bus 3. A rule with `@<phys>`
/// also needs the phys string to be equal; a rule without it matches any
/// phys.
fn id_matches(rule: &str, facts: &DeviceFacts) -> bool {
    let Some((fields, phys)) = parse_id(rule) else {
        return false;
    };
    let ours = [
        u32::from(facts.bus),
        u32::from(facts.vendor),
        u32::from(facts.product),
        u32::from(facts.version),
        name_hash(&facts.name),
    ];
    fields == ours && phys.is_none_or(|p| p == facts.phys)
}

/// Reports whether `rule` names `facts`. Names, paths and uniq values
/// compare exactly. A path matches the event node or any of its
/// `/dev/input/by-id` links. An empty uniq never matches.
pub fn matches(rule: &DeviceMatch, facts: &DeviceFacts) -> bool {
    match rule {
        DeviceMatch::Name(name) => *name == facts.name,
        DeviceMatch::Path(path) => *path == facts.node || facts.by_id.iter().any(|p| p == path),
        DeviceMatch::Id(id) => id_matches(id, facts),
        DeviceMatch::Uniq(uniq) => !uniq.is_empty() && *uniq == facts.uniq,
    }
}

/// The first rule in `rules` that names `facts`.
pub fn first_match<'a>(rules: &'a [DeviceMatch], facts: &DeviceFacts) -> Option<&'a DeviceMatch> {
    rules.iter().find(|r| matches(r, facts))
}

/// A rule as `cabbie devices` prints it: `name "…"`, `path "…"`, `id "…"`
/// or `uniq "…"`.
#[derive(Clone, Copy, Debug)]
pub struct ShowRule<'a>(pub &'a DeviceMatch);

impl fmt::Display for ShowRule<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, value) = match self.0 {
            DeviceMatch::Name(v) => ("name", v),
            DeviceMatch::Path(v) => ("path", v),
            DeviceMatch::Id(v) => ("id", v),
            DeviceMatch::Uniq(v) => ("uniq", v),
        };
        write!(f, "{kind} {value:?}")
    }
}

#[cfg(test)]
mod tests;
