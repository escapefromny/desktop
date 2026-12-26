//! Tests of `daemon::resolve`.

use super::{exported_convention, gtk3_reader_applies, late_harvest_applies};
use crate::harvest::scan::ScanResult;
use crate::harvest::{build_draft, BinaryIdentity};
use crate::frame::Convention;
use crate::state::MenuSource;
use crate::resolve::Step;
use crate::state::FrameContext;

fn ctx(generation: u64, step: Step) -> FrameContext {
    FrameContext { generation, step, ..FrameContext::default() }
}

#[test]
fn a_late_harvest_refreshes_only_its_own_focus_on_step_5() {
    assert!(late_harvest_applies(4, &ctx(4, Step::Standard), 4));
    // Focus moved on: a later FocusChanged started (seq), or is
    // installed (current).
    assert!(!late_harvest_applies(5, &ctx(4, Step::Standard), 4));
    assert!(!late_harvest_applies(5, &ctx(5, Step::Standard), 4));
    // Not installed yet (its FocusChanged still runs).
    assert!(!late_harvest_applies(4, &ctx(3, Step::Standard), 4));
    // The focus did not need the harvest.
    for step in [Step::Curated, Step::Exported, Step::Gtk3, Step::Harvest] {
        assert!(!late_harvest_applies(4, &ctx(4, step), 4), "{step:?}");
    }
}

#[test]
fn the_gtk3_reader_is_skipped_only_for_a_gtk4_only_binary() {
    let draft = |needed: &[&str]| {
        let mut scan = ScanResult::default();
        scan.needed = needed.iter().map(|s| s.to_string()).collect();
        let identity = BinaryIdentity { path: "/usr/bin/app".into(), mtime_secs: 0, mtime_nanos: 0, size: 1, build_id: None };
        build_draft(identity, scan)
    };
    assert!(!gtk3_reader_applies(Some(&draft(&["libgtk-4.so.1", "libadwaita-1.so.0"]))));
    assert!(gtk3_reader_applies(Some(&draft(&["libgtk-3.so.0"]))));
    assert!(gtk3_reader_applies(Some(&draft(&["libgtk-3.so.0", "libgtk-4.so.1"]))), "both");
    assert!(gtk3_reader_applies(Some(&draft(&["libc.so.6"]))), "neither");
    assert!(gtk3_reader_applies(None), "not ready, or no harvest");
}

#[test]
fn an_exported_gmenu_is_known_and_a_dbusmenu_is_not() {
    let gmenu = MenuSource::GMenuModel {
        bus_name: ":1.5".into(),
        menubar_path: "/m".into(),
        app_actions_path: String::new(),
        win_actions_path: String::new(),
    };
    assert_eq!(exported_convention(&gmenu), Convention::Gtk);
    let dbusmenu = MenuSource::Dbusmenu {
        sender: ":1.6".into(),
        object_path: zbus::zvariant::OwnedObjectPath::try_from("/menu").unwrap(),
    };
    assert_eq!(exported_convention(&dbusmenu), Convention::Unknown);
    assert_eq!(exported_convention(&MenuSource::None), Convention::Unknown);
}
