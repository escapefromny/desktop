//! Tests for the accelerator rules: token reading, precedence and
//! conflicts, the draft's items annotated, and app-shaped fixtures from
//! the r7 research (`tests/fixtures/harvest/`).

mod annotate;
mod apps;
mod rules;
mod rules_conflicts;
mod token;

use crate::harvest::model::{BinaryIdentity, Provenance, ResourceOrigin};
use crate::harvest::scan::{ScanResult, UiDoc};
use crate::harvest::{build_draft, AppDraft};

use super::{ActionRef, AppKeys, DialogItem, Inputs};

/// A fixture under `tests/fixtures/harvest/`.
pub(super) fn fixture(name: &str) -> String {
    let p = format!(
        "{}/tests/fixtures/harvest/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"))
}

/// A draft of `docs` (resource path, text) in the binary's
/// `.gresource.app` section, the binary linking `needed`.
pub(super) fn draft_of(docs: &[(&str, String)], needed: &[&str]) -> AppDraft {
    let identity = BinaryIdentity {
        path: "/usr/bin/example".into(),
        mtime_secs: 0,
        mtime_nanos: 0,
        size: 1,
        build_id: None,
    };
    let mut scan = ScanResult::default();
    scan.needed = needed.iter().map(|s| s.to_string()).collect();
    scan.docs = docs
        .iter()
        .map(|(resource, text)| UiDoc {
            provenance: Provenance {
                file: "/usr/bin/example".into(),
                origin: ResourceOrigin::ElfSection {
                    section: ".gresource.app".into(),
                    resource: resource.to_string(),
                },
            },
            text: text.clone(),
        })
        .collect();
    build_draft(identity, scan)
}

pub(super) fn at(action: &str) -> ActionRef {
    ActionRef::plain(action)
}

pub(super) fn claim(action: &str, accel: &str) -> (ActionRef, String) {
    (at(action), accel.into())
}

pub(super) fn titled(title: &str, accel: &str) -> DialogItem {
    DialogItem {
        title: title.into(),
        accel: Some(accel.into()),
        action: None,
    }
}

pub(super) fn named(title: &str, action: &str, accel: Option<&str>) -> DialogItem {
    DialogItem {
        title: title.into(),
        accel: accel.map(Into::into),
        action: Some(action.into()),
    }
}

/// The key `keys` gives an item of `action` titled `title`, as text.
pub(super) fn key(
    keys: &AppKeys,
    action: &str,
    titles: &[&str],
    own: Option<&str>,
) -> Option<String> {
    keys.key(&at(action), titles, own).map(|k| k.accel)
}

pub(super) fn keys(inputs: Inputs) -> AppKeys {
    AppKeys::new(inputs)
}
