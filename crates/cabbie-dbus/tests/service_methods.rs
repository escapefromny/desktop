//! Every method of `com.escapefromny.cabbie1` against a private bus, with
//! the `StatusChanged` each one sends or must not send.

mod common;

use cabbie_config::settings::{CapslockMode, OptionChars};
use cabbie_config::{Context, Feature, Focus, KbType, Setting, SettingValue};
use cabbie_dbus::runtime::RuntimeStore;
use cabbie_dbus::{DeviceClass, DeviceStatus};
use common::fake::Call;
use common::service::Harness;
use zbus::zvariant::Value;

fn focus(app_id: &str, wm_class: &str, title: &str) -> Focus {
    Focus {
        app_id: app_id.into(),
        wm_class: wm_class.into(),
        title: title.into(),
    }
}

#[test]
fn set_focus_signals_on_app_changes_but_not_title_changes() {
    let mut h = Harness::start("set-focus");
    let firefox = ("org.mozilla.firefox", "firefox", "Inbox");
    assert_eq!(h.signals_for("SetFocus", &firefox), 1);
    assert_eq!(
        h.status().engine.focus,
        focus("org.mozilla.firefox", "firefox", "Inbox")
    );
    // A title-only change is applied and visible, but not announced.
    let retitled = ("org.mozilla.firefox", "firefox", "Drafts");
    assert_eq!(h.signals_for("SetFocus", &retitled), 0);
    assert_eq!(h.status().engine.focus.title, "Drafts");
    // The same tuple again changes nothing.
    assert_eq!(h.signals_for("SetFocus", &retitled), 0);
    // Changing only the app_id or only the wm_class is a change.
    assert_eq!(
        h.signals_for("SetFocus", &("other", "firefox", "Drafts")),
        1
    );
    assert_eq!(h.signals_for("SetFocus", &("other", "kitty", "Drafts")), 1);
    // The overview tuple (keys.md, Focus and context).
    assert_eq!(
        h.signals_for("SetFocus", &("org.gnome.Shell", "gnome-shell", "")),
        1
    );
    assert_eq!(h.control.calls().len(), 6, "every call reaches the engine");
    assert_eq!(
        h.control.calls()[5],
        Call::Focus(focus("org.gnome.Shell", "gnome-shell", ""))
    );
}

#[test]
fn set_focus_passes_arbitrary_text_through() {
    let mut h = Harness::start("focus-text");
    let title = "Re: «naïve» café — 日本語 \"quoted\" \n tab\t";
    assert_eq!(h.signals_for("SetFocus", &("", "", title)), 0, "title only");
    assert_eq!(h.status().engine.focus, focus("", "", title));
}

#[test]
fn set_screen_focus_and_set_enabled_signal_only_on_change() {
    let mut h = Harness::start("flags");
    assert_eq!(h.signals_for("SetScreenFocus", &(false,)), 1);
    assert!(!h.status().engine.screen_focus);
    assert_eq!(h.signals_for("SetScreenFocus", &(false,)), 0);
    assert_eq!(h.signals_for("SetScreenFocus", &(true,)), 1);
    assert_eq!(h.signals_for("SetEnabled", &(false,)), 1);
    assert!(!h.status().engine.enabled);
    assert_eq!(h.signals_for("SetEnabled", &(false,)), 0);
    assert_eq!(h.signals_for("SetEnabled", &(true,)), 1);
    assert_eq!(
        h.control.calls(),
        [
            Call::ScreenFocus(false),
            Call::ScreenFocus(false),
            Call::ScreenFocus(true),
            Call::Enabled(false),
            Call::Enabled(false),
            Call::Enabled(true),
        ]
    );
    // Enabled is not a runtime toggle: the extension re-applies it.
    assert!(!h.runtime_path.exists());
}

#[test]
fn set_feature_applies_persists_and_signals() {
    let mut h = Harness::start("feature");
    assert_eq!(h.signals_for("SetFeature", &("dialog_ergo", false)), 1);
    assert!(!h.status().engine.features.contains(Feature::DialogErgo));
    assert_eq!(
        h.control.calls(),
        [Call::Feature(Feature::DialogErgo, false)]
    );
    let (store, diag) = RuntimeStore::load(&h.runtime_path);
    assert_eq!(diag, None);
    assert_eq!(store.state().feature(Feature::DialogErgo), Some(false));
    assert_eq!(h.signals_for("SetFeature", &("dialog_ergo", false)), 0);
    assert_eq!(h.signals_for("SetFeature", &("user_f", false)), 1);
    let (store, _) = RuntimeStore::load(&h.runtime_path);
    assert_eq!(store.state().feature(Feature::UserF), Some(false));
    assert!(h.logs().is_empty());
}

#[test]
fn set_setting_takes_strings_for_enums_and_booleans_for_flags() {
    let mut h = Harness::start("setting");
    let cmd = Value::from("esc_and_cmd");
    assert_eq!(h.signals_for("SetSetting", &("capslock_mode", cmd)), 1);
    let flag = Value::from(false);
    assert_eq!(h.signals_for("SetSetting", &("forced_numpad", flag)), 1);
    let abc = Value::from("abc");
    assert_eq!(h.signals_for("SetSetting", &("option_chars", abc)), 1);
    let ibm = Value::from("ibm");
    assert_eq!(h.signals_for("SetSetting", &("kbtype_override", ibm)), 1);
    let settings = h.status().engine.settings;
    assert_eq!(settings.capslock_mode, CapslockMode::EscAndCmd);
    assert_eq!(settings.option_chars, OptionChars::Abc);
    assert!(!settings.forced_numpad);
    assert_eq!(settings.kbtype_override.forced(), Some(KbType::Ibm));
    let (store, _) = RuntimeStore::load(&h.runtime_path);
    assert_eq!(
        store.state().setting(Setting::CapslockMode),
        Some(SettingValue::Choice("esc_and_cmd"))
    );
    assert_eq!(
        store.state().setting(Setting::ForcedNumpad),
        Some(SettingValue::Bool(false))
    );
    // Setting the current value again is not a change.
    let again = Value::from("abc");
    assert_eq!(h.signals_for("SetSetting", &("option_chars", again)), 0);
}

#[test]
fn every_setting_accepts_every_one_of_its_values() {
    let h = Harness::start("every-setting");
    for &s in Setting::ALL {
        let values: Vec<Value<'static>> = match s.choices() {
            Some(choices) => choices.iter().map(|&c| Value::from(c)).collect(),
            None => vec![Value::from(true), Value::from(false)],
        };
        for v in values {
            h.call("SetSetting", &(s.name(), v.clone()))
                .unwrap_or_else(|e| panic!("{s} = {v:?}: {e}"));
            let got = h.status().engine.settings.get(s);
            let expect = match v {
                Value::Bool(b) => SettingValue::Bool(b),
                Value::Str(c) => s.choice(&c).unwrap(),
                _ => unreachable!(),
            };
            assert_eq!(got, expect, "{s}");
        }
    }
    assert!(h.logs().is_empty());
}

#[test]
fn a_failed_save_is_logged_and_the_toggle_still_applies() {
    let mut h = Harness::start("save-fails");
    // Make the state file's path a non-empty directory: rename fails.
    h.fixture.write("state/cabbie/runtime.toml/blocker", "x");
    assert_eq!(h.signals_for("SetFeature", &("finder_mods", false)), 1);
    assert!(!h.status().engine.features.contains(Feature::FinderMods));
    let logs = h.logs();
    assert_eq!(logs.len(), 1, "{logs:?}");
    assert!(logs[0].contains("runtime.toml"), "{logs:?}");
    assert_eq!(
        h.signals_for("SetSetting", &("multi_lang", Value::from(true))),
        1
    );
    assert_eq!(h.logs().len(), 2);
}

#[test]
fn refresh_announces_changes_made_inside_the_daemon() {
    let mut h = Harness::start("refresh");
    let conn = h.handle.connection().clone();
    let handle = &h.handle;
    let control = h.control.clone();
    let n = h.signals.count_via(&conn, || {
        control.edit(|s| {
            s.devices.push(DeviceStatus {
                name: "cabbie-test kbd".into(),
                class: DeviceClass::Keyboard,
                kbtype: Some(KbType::Apple),
                grabbed: true,
                id: "usb-05ac-024f".into(),
            });
            s.context = Context::Terminal;
        });
        assert!(handle.refresh().unwrap());
    });
    assert_eq!(n, 1);
    // Nothing changed since: no signal.
    let n = h
        .signals
        .count_via(&conn, || assert!(!handle.refresh().unwrap()));
    assert_eq!(n, 0);
    // A title-only change made inside the daemon is not announced either.
    let n = h.signals.count_via(&conn, || {
        control.edit(|s| s.focus.title = "new".into());
        assert!(!handle.refresh().unwrap());
    });
    assert_eq!(n, 0);
    let status = h.status();
    assert_eq!(status.engine.devices.len(), 1);
    assert_eq!(status.engine.context, Context::Terminal);
    assert_eq!(status.engine.focus.title, "new");
}

#[test]
fn update_runs_on_the_control_and_refreshes() {
    let mut h = Harness::start("update");
    let conn = h.handle.connection().clone();
    let handle = &h.handle;
    let n = h.signals.count_via(&conn, || {
        let sent = handle
            .update(|c| c.edit(|s| s.active_keymaps = vec!["browsers".into()]))
            .unwrap();
        assert!(sent);
    });
    assert_eq!(n, 1);
    assert_eq!(h.status().engine.active_keymaps, ["browsers"]);
    assert_eq!(h.handle.status().unwrap(), h.status());
}

#[test]
fn config_error_is_reported_and_cleared() {
    let mut h = Harness::start("config-error");
    assert_eq!(h.status().config_error, None);
    assert_eq!(*h.status_dict()["config_error"], Value::from(""));
    let error = "/home/u/.config/escapefromny/keys/settings.toml:3:7: unknown key `x`";
    let conn = h.handle.connection().clone();
    let handle = &h.handle;
    let n = h.signals.count_via(&conn, || {
        assert!(handle.set_config_error(Some(error.into())).unwrap());
    });
    assert_eq!(n, 1);
    assert_eq!(h.status().config_error.as_deref(), Some(error));
    let n = h.signals.count_via(&conn, || {
        assert!(!handle.set_config_error(Some(error.into())).unwrap());
    });
    assert_eq!(n, 0, "the same error again is not a change");
    let n = h.signals.count_via(&conn, || {
        assert!(handle.set_config_error(None).unwrap());
    });
    assert_eq!(n, 1);
    assert_eq!(h.status().config_error, None);
}
