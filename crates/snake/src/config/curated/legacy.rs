//! The legacy curated format: `{"defaults": {menu name: [entries]}}`,
//! each entry `{label, accel?, url?, exec?}` or `"---"`.
//!
//! Read exactly as earlier snakes read it (unknown fields and sibling keys
//! of `defaults` ignored, strings other than `"---"` skipped) and turned
//! into items the way those snakes' menus always were (`from_wire`, url
//! before exec before the keystroke), so a converted v2 file can be
//! compared with its original item for item. Menus are untagged: the frame
//! detects their roles from their labels.

use indexmap::IndexMap;
use serde::Deserialize;
use serde_json::Value;

use super::Bad;
use crate::config::format::{config_to_menuitems, ConfigEntry, MenuConfig};
use crate::menu::wire::{from_wire, Origin};
use crate::menu::Item;

/// `text` is the whole file, already known to be a JSON object with a
/// `defaults` key. It is read again here into an ordered map, since
/// `serde_json::Map` does not keep the menus' order.
pub(super) fn parse(text: &str) -> Result<Vec<Item>, Bad> {
    #[derive(Deserialize)]
    struct Root {
        defaults: IndexMap<String, Value>,
    }
    let root: Root = serde_json::from_str(text)
        .map_err(|_| ("defaults".to_string(), "expected an object of menus (menu name: list of entries)".to_string()))?;
    let mut config = MenuConfig::new();
    for (name, entries) in root.defaults {
        let at = format!("defaults[{name:?}]");
        let Value::Array(entries) = entries else {
            return Err((at, "expected a list of entries".into()));
        };
        let mut parsed = Vec::with_capacity(entries.len());
        for (i, entry) in entries.iter().enumerate() {
            let entry = ConfigEntry::deserialize(entry).map_err(|_| {
                let message = "expected {\"label\": ..., with \"accel\", \"url\" or \"exec\"} or \"---\"";
                (format!("{at}[{i}]"), message.to_string())
            })?;
            parsed.push(entry);
        }
        config.insert(name, parsed);
    }
    Ok(config_to_menuitems(config).iter().map(|m| from_wire(m, Origin::Curated)).collect())
}
