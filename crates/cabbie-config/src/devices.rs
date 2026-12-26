//! The device rules in `settings.toml` (keys.md, Devices).
//!
//! Rules compare exactly; they are not patterns, so a typo can never make
//! cabbie grab more devices than intended.

use crate::context::KbType;

/// How a rule identifies a device.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DeviceMatch {
    /// The device name, as `cabbie devices` prints it.
    Name(String),
    /// A `/dev/input/by-id/…` path, or a `/dev/input/eventN` path
    /// (discouraged: event numbers change across boots).
    Path(String),
    /// The synthetic ID `b<bus>:v<vendor>:p<product>:e<version>:n<hash>`,
    /// optionally followed by `@<phys>`.
    Id(String),
    /// The device's uniq value.
    Uniq(String),
}

/// A keyboard type forced for one device.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DeviceOverride {
    pub device: DeviceMatch,
    pub kbtype: KbType,
}

/// Include, exclude, keypad-exclude and type-override rules.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct DeviceRules {
    pub(crate) include: Vec<DeviceMatch>,
    pub(crate) exclude: Vec<DeviceMatch>,
    pub(crate) keypad_exclude: Vec<DeviceMatch>,
    pub(crate) overrides: Vec<DeviceOverride>,
}

impl DeviceRules {
    /// Devices to grab even if they are virtual.
    pub fn include(&self) -> &[DeviceMatch] {
        &self.include
    }

    /// Devices never to grab. Exclude wins over include.
    pub fn exclude(&self) -> &[DeviceMatch] {
        &self.exclude
    }

    /// Devices the numpad modmaps do not apply to.
    pub fn keypad_exclude(&self) -> &[DeviceMatch] {
        &self.keypad_exclude
    }

    /// Per-device keyboard types, in file order.
    pub fn overrides(&self) -> &[DeviceOverride] {
        &self.overrides
    }
}

/// Whether `id` has the synthetic ID shape: `b`, `v`, `p`, `e` and `n`
/// fields of hex digits separated by `:`, then optionally `@` and a
/// non-empty phys string.
pub(crate) fn is_synthetic_id(id: &str) -> bool {
    let (fields, phys) = match id.split_once('@') {
        Some((f, p)) => (f, Some(p)),
        None => (id, None),
    };
    if phys.is_some_and(str::is_empty) {
        return false;
    }
    let parts: Vec<&str> = fields.split(':').collect();
    parts.len() == 5
        && parts
            .iter()
            .zip(['b', 'v', 'p', 'e', 'n'])
            .all(|(part, tag)| {
                part.strip_prefix(tag).is_some_and(|hex| {
                    !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit())
                })
            })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_ids() {
        for ok in [
            "b0003:v05ac:p024f:e0111:n1a2b3c4d",
            "b3:v5ac:p24f:e111:nABCDEF",
            "b0003:v05ac:p024f:e0111:n1a2b@usb-0000:00:14.0-1/input0",
        ] {
            assert!(is_synthetic_id(ok), "{ok}");
        }
        for bad in [
            "",
            "b0003:v05ac:p024f:e0111",
            "b0003:v05ac:p024f:e0111:n1a2b:x1",
            "v05ac:b0003:p024f:e0111:n1a2b",
            "b0003:v05ac:p024f:e0111:n",
            "b0003:v05ac:p024f:e0111:nzz",
            "b0003:v05ac:p024f:e0111:n12@",
            "B0003:v05ac:p024f:e0111:n12",
        ] {
            assert!(!is_synthetic_id(bad), "{bad}");
        }
    }

    #[test]
    fn accessors() {
        let rules = DeviceRules {
            include: vec![DeviceMatch::Name("a".into())],
            exclude: vec![DeviceMatch::Uniq("u".into())],
            keypad_exclude: vec![DeviceMatch::Path("/dev/input/by-id/x".into())],
            overrides: vec![DeviceOverride {
                device: DeviceMatch::Id("b1:v1:p1:e1:n1".into()),
                kbtype: KbType::Ibm,
            }],
        };
        assert_eq!(rules.include().len(), 1);
        assert_eq!(rules.exclude()[0], DeviceMatch::Uniq("u".into()));
        assert_eq!(rules.keypad_exclude().len(), 1);
        assert_eq!(rules.overrides()[0].kbtype, KbType::Ibm);
        assert_eq!(DeviceRules::default().include(), []);
    }
}
