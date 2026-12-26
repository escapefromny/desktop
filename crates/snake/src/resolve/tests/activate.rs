//! Activation of AT-SPI items: the keystroke a widget-scoped item offers
//! (A1-11) travels with its offered id, and comes back from ActivateItem
//! only when A1 says the action could not be sent to the focused widget.

use super::*;
use crate::atspi::{AtspiError, FocusRefusal};
use crate::daemon::route::after_atspi;
use crate::menu::avail::{Avail, Availability};
use crate::menu::wire::to_wire;
use crate::offered::Offered;

struct All;
impl Availability for All {
    fn check(&self, _: &Item, _: &Source) -> Avail {
        Avail::Enabled
    }
}

fn not_on_focus(name: &str, why: FocusRefusal) -> Result<(), AtspiError> {
    Err(AtspiError::NotOnFocus { action: name.into(), why })
}

#[test]
fn a_widget_scoped_item_offers_its_keystroke_with_its_id() {
    let paste = Item::item("Paste").with_source(atspi("clipboard.paste")).with_source(keys("<Primary>v"));
    let mi = to_wire(&paste, &All);
    assert_eq!((mi.id.as_str(), mi.action.as_str()), ("a:clipboard.paste", "clipboard.paste"));
    assert_eq!(mi.fallback_keys, "<Primary>v");
    // Never sent to the extension.
    assert!(!serde_json::to_string(&mi).unwrap().contains("fallback"));
    // A window action is not widget-scoped: no fallback (L1-4).
    let save = Item::item("Save").with_source(atspi("page.save")).with_source(keys("<Primary>s"));
    assert_eq!(to_wire(&save, &All).fallback_keys, "");
    // Nor is any other source's item.
    let g = Item::item("Copy").with_source(gtk("win.copy")).with_source(keys("<Primary>c"));
    assert_eq!(to_wire(&g, &All).fallback_keys, "");
}

#[test]
fn the_offered_set_keeps_the_fallback_per_pair_and_focus() {
    let paste = to_wire(&Item::item("Paste").with_source(atspi("clipboard.paste")).with_source(keys("<Primary>v")), &All);
    let save = to_wire(&Item::item("Save").with_source(atspi("page.save")), &All);
    let mut o = Offered::default();
    o.reset(4);
    o.record(4, &[paste, save]);
    assert_eq!(o.fallback(4, "a:clipboard.paste", "clipboard.paste").as_deref(), Some("<Primary>v"));
    assert_eq!(o.fallback(4, "a:page.save", "page.save"), None);
    assert!(o.allows(4, "a:page.save", "page.save"));
    // Another action with the same id, another focus, a forged id: none.
    assert_eq!(o.fallback(4, "a:clipboard.paste", "clipboard.cut"), None);
    assert_eq!(o.fallback(3, "a:clipboard.paste", "clipboard.paste"), None);
    // A refresh (S1-16): a click snapshotted before it keeps its fallback.
    o.advance(5);
    assert_eq!(o.fallback(4, "a:clipboard.paste", "clipboard.paste").as_deref(), Some("<Primary>v"));
    assert_eq!(o.fallback(5, "a:clipboard.paste", "clipboard.paste").as_deref(), Some("<Primary>v"));
    o.reset(6);
    for generation in [4, 5, 6] {
        assert_eq!(o.fallback(generation, "a:clipboard.paste", "clipboard.paste"), None);
    }
}

#[test]
fn not_on_focus_sends_the_keystroke_for_widget_actions_only() {
    let keys = Some("<Primary>v".to_string());
    for why in [FocusRefusal::WindowInactive, FocusRefusal::FocusMoved] {
        assert_eq!(after_atspi("clipboard.paste", not_on_focus("clipboard.paste", why), keys.clone()), keys);
    }
    // Ran: nothing to send.
    assert_eq!(after_atspi("clipboard.paste", Ok(()), keys.clone()), None);
    // No keystroke offered: nothing.
    assert_eq!(after_atspi("clipboard.paste", not_on_focus("clipboard.paste", FocusRefusal::FocusMoved), None), None);
    // A window action is never answered with a keystroke, whatever A1 says.
    assert_eq!(after_atspi("page.save", not_on_focus("page.save", FocusRefusal::FocusMoved), keys.clone()), None);
}

#[test]
fn other_refusals_run_nothing() {
    let keys = Some("<Primary>v".to_string());
    let errors = [
        AtspiError::ActionAbsent("clipboard.paste".into()),
        AtspiError::ActionRefused("clipboard.paste".into()),
        // A DoAction that timed out may have run: never run it twice.
        AtspiError::Timeout("DoAction".into()),
        AtspiError::Bus("gone".into()),
        AtspiError::NoFrame,
    ];
    for e in errors {
        assert_eq!(after_atspi("clipboard.paste", Err(e.clone()), keys.clone()), None, "{e}");
    }
}
