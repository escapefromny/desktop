//! `Status()`'s `a{sv}` form, both ways.

use std::collections::HashMap;
use std::fmt;

use cabbie_config::{Context, Feature, Features, Focus, KbType, Setting, SettingValue, Settings};
use zbus::zvariant::{OwnedValue, Value};

use super::{DeviceClass, DeviceStatus, EngineStatus, Status};

/// `Status()`'s reply type.
pub type Dict = HashMap<String, OwnedValue>;

fn owned(v: impl Into<Value<'static>>) -> OwnedValue {
    OwnedValue::try_from(v.into()).expect("a value without file descriptors")
}

fn setting_value(v: SettingValue) -> OwnedValue {
    match v {
        SettingValue::Bool(b) => owned(b),
        SettingValue::Choice(c) => owned(c),
    }
}

fn device_dict(d: &DeviceStatus) -> Dict {
    let kbtype = d.kbtype.map_or("", KbType::name);
    Dict::from([
        ("name".into(), owned(d.name.clone())),
        ("class".into(), owned(d.class.name())),
        ("kbtype".into(), owned(kbtype)),
        ("grabbed".into(), owned(d.grabbed)),
        ("id".into(), owned(d.id.clone())),
    ])
}

impl Status {
    /// The `a{sv}` that `Status()` returns, with every key in
    /// dbus-contract.md.
    pub fn to_dict(&self) -> Dict {
        let e = &self.engine;
        let focus = (
            e.focus.app_id.clone(),
            e.focus.wm_class.clone(),
            e.focus.title.clone(),
        );
        let features: HashMap<String, bool> = Feature::ALL
            .iter()
            .map(|&f| (f.name().to_owned(), e.features.contains(f)))
            .collect();
        let settings: Dict = Setting::ALL
            .iter()
            .map(|&s| (s.name().to_owned(), setting_value(e.settings.get(s))))
            .collect();
        let choices: HashMap<String, Vec<String>> = Setting::ALL
            .iter()
            .filter_map(|&s| Some((s.name().to_owned(), to_strings(s.choices()?))))
            .collect();
        let devices: Vec<Dict> = e.devices.iter().map(device_dict).collect();
        Dict::from([
            ("version".into(), owned(self.version.clone())),
            ("enabled".into(), owned(e.enabled)),
            ("screen_focus".into(), owned(e.screen_focus)),
            ("context".into(), owned(e.context.name())),
            ("focus".into(), owned(focus)),
            ("groups".into(), owned(e.groups.clone())),
            ("active_keymaps".into(), owned(e.active_keymaps.clone())),
            ("devices".into(), owned(devices)),
            ("features".into(), owned(features)),
            ("settings".into(), owned(settings)),
            ("setting_choices".into(), owned(choices)),
            (
                "config_error".into(),
                owned(self.config_error.clone().unwrap_or_default()),
            ),
            ("desktop".into(), owned(e.desktop.clone())),
            ("distro".into(), owned(e.distro.clone())),
            (
                "desktop_version".into(),
                owned(e.desktop_version.map(|v| v.to_string()).unwrap_or_default()),
            ),
            ("keymap_generation".into(), owned(e.keymap_generation)),
        ])
    }

    /// Reads a `Status()` reply, for clients such as `cabbie context`.
    /// Keys this version does not know are ignored, as are unknown feature
    /// and setting names, so a newer daemon still decodes. `desktop`,
    /// `distro` and `desktop_version`, which older daemons (0.1.1 and
    /// before) do not send, read as unknown when missing, and
    /// `keymap_generation` as 0. Any other missing key, or a value of the
    /// wrong type, is an error.
    pub fn from_dict(dict: &Dict) -> Result<Status, DecodeError> {
        let focus = decode_focus(dict)?;
        let context: String = get(dict, "context")?;
        let devices: Vec<Dict> = get(dict, "devices")?;
        let config_error: String = get(dict, "config_error")?;
        let engine = EngineStatus {
            enabled: get(dict, "enabled")?,
            screen_focus: get(dict, "screen_focus")?,
            context: Context::from_name(&context)
                .ok_or_else(|| DecodeError::value("context", &context))?,
            focus,
            groups: get(dict, "groups")?,
            active_keymaps: get(dict, "active_keymaps")?,
            devices: devices
                .iter()
                .map(decode_device)
                .collect::<Result<_, _>>()?,
            features: decode_features(get(dict, "features")?),
            settings: decode_settings(&get(dict, "settings")?)?,
            desktop: optional(dict, "desktop")?,
            distro: optional(dict, "distro")?,
            desktop_version: decode_version(dict)?,
            keymap_generation: match dict.get("keymap_generation") {
                Some(_) => get(dict, "keymap_generation")?,
                None => 0,
            },
        };
        Ok(Status {
            version: get(dict, "version")?,
            config_error: (!config_error.is_empty()).then_some(config_error),
            engine,
        })
    }
}

fn to_strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|&n| n.to_owned()).collect()
}

fn get<T>(dict: &Dict, key: &str) -> Result<T, DecodeError>
where
    T: TryFrom<OwnedValue>,
{
    let value = dict.get(key).ok_or_else(|| DecodeError::missing(key))?;
    let value = value.try_clone().map_err(|_| DecodeError::kind(key))?;
    T::try_from(value).map_err(|_| DecodeError::kind(key))
}

/// A string key an older daemon may not send: empty when missing.
fn optional(dict: &Dict, key: &str) -> Result<String, DecodeError> {
    match dict.get(key) {
        Some(_) => get(dict, key),
        None => Ok(String::new()),
    }
}

/// `desktop_version`: a major version as text, empty or missing when
/// unknown.
fn decode_version(dict: &Dict) -> Result<Option<u32>, DecodeError> {
    let text = optional(dict, "desktop_version")?;
    if text.is_empty() {
        return Ok(None);
    }
    text.parse()
        .map(Some)
        .map_err(|_| DecodeError::value("desktop_version", &text))
}

/// `focus`, read by hand: zvariant panics converting a structure with the
/// wrong number of fields to a tuple.
fn decode_focus(dict: &Dict) -> Result<Focus, DecodeError> {
    let value = dict
        .get("focus")
        .ok_or_else(|| DecodeError::missing("focus"))?;
    let Value::Structure(s) = &**value else {
        return Err(DecodeError::kind("focus"));
    };
    let fields: Vec<&str> = s
        .fields()
        .iter()
        .map(|f| match f {
            Value::Str(s) => Some(s.as_str()),
            _ => None,
        })
        .collect::<Option<_>>()
        .ok_or_else(|| DecodeError::kind("focus"))?;
    let [app_id, wm_class, title] = fields[..] else {
        return Err(DecodeError::kind("focus"));
    };
    Ok(Focus {
        app_id: app_id.to_owned(),
        wm_class: wm_class.to_owned(),
        title: title.to_owned(),
    })
}

fn decode_device(d: &Dict) -> Result<DeviceStatus, DecodeError> {
    let class: String = get(d, "class")?;
    let kbtype: String = get(d, "kbtype")?;
    Ok(DeviceStatus {
        name: get(d, "name")?,
        class: DeviceClass::from_name(&class)
            .ok_or_else(|| DecodeError::value("devices.class", &class))?,
        kbtype: match kbtype.as_str() {
            "" => None,
            k => Some(KbType::from_name(k).ok_or_else(|| DecodeError::value("devices.kbtype", k))?),
        },
        grabbed: get(d, "grabbed")?,
        id: get(d, "id")?,
    })
}

fn decode_features(map: HashMap<String, bool>) -> Features {
    map.iter()
        .filter(|&(_, &on)| on)
        .filter_map(|(name, _)| Feature::from_name(name))
        .collect()
}

fn decode_settings(map: &Dict) -> Result<Settings, DecodeError> {
    let mut settings = Settings::default();
    for &setting in Setting::ALL {
        let key = setting.name();
        let Some(value) = map.get(key) else { continue };
        let value = match &**value {
            Value::Bool(b) => SettingValue::Bool(*b),
            Value::Str(s) => setting
                .choice(s)
                .ok_or_else(|| DecodeError::value(key, s.as_str()))?,
            _ => return Err(DecodeError::kind(key)),
        };
        settings
            .set(setting, value)
            .map_err(|_| DecodeError::kind(key))?;
    }
    Ok(settings)
}

/// Why a `Status()` reply could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodeError(String);

impl DecodeError {
    fn missing(key: &str) -> Self {
        DecodeError(format!("Status() has no `{key}`"))
    }

    fn kind(key: &str) -> Self {
        DecodeError(format!("Status() `{key}` has the wrong type"))
    }

    fn value(key: &str, value: &str) -> Self {
        DecodeError(format!("Status() `{key}` has an unknown value `{value}`"))
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DecodeError {}
