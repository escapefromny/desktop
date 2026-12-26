//! [`Scenario`]: the context a `cabbie test` run sets up, its steps, and
//! the parsers for the command-line flags that build it.

use cabbie_config::{Feature, Focus, InputCombo, KbType, Key, Setting, SettingValue};

use crate::env::Environment;

/// The keyboard a scenario types on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyboard {
    /// A keyboard the device layer identified as this type.
    Type(KbType),
    /// A PC keyboard, which `pc_layout` resolves.
    Pc,
}
/// One thing to press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// A combo in Mac terms (`Shift-Cmd-N`): its roles and raw keys are
    /// held as such, and its key is tapped as if modmaps had produced it.
    Combo(InputCombo),
    /// Physical keys (`keys:LEFTMETA+C`): pressed in order through the
    /// whole pipeline, modmaps and role tables included, then released in
    /// reverse.
    Keys(Vec<Key>),
}

/// The prefix of a physical step.
pub const KEYS_PREFIX: &str = "keys:";

/// A context and the steps to play in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scenario {
    pub focus: Focus,
    pub keyboard: Keyboard,
    /// The device name `when.device` sees.
    pub device: String,
    pub env: Environment,
    pub settings: Vec<(Setting, SettingValue)>,
    pub features: Vec<(Feature, bool)>,
    /// State variables by name, with values as written (`true`, `´`).
    pub state: Vec<(String, String)>,
    pub numlock: bool,
    pub capslock: bool,
    /// How many times each step's last key is tapped (multitap).
    pub taps: usize,
    pub steps: Vec<Step>,
}

/// The device name a scenario uses unless told otherwise.
pub const DEFAULT_DEVICE: &str = "cabbie-test keyboard";

impl Scenario {
    /// An Apple keyboard, `app` as both wm_class and app_id, an empty
    /// title, no desktop, every feature and setting at its config value.
    pub fn new(app: &str) -> Scenario {
        Scenario {
            focus: Focus {
                app_id: app.into(),
                wm_class: app.into(),
                title: String::new(),
            },
            keyboard: Keyboard::Type(KbType::Apple),
            device: DEFAULT_DEVICE.into(),
            env: Environment::default(),
            settings: Vec::new(),
            features: Vec::new(),
            state: Vec::new(),
            numlock: false,
            capslock: false,
            taps: 1,
            steps: Vec::new(),
        }
    }

    /// Parses a step: `keys:A+B` is physical, anything else a combo.
    pub fn step(text: &str) -> Result<Step, String> {
        if let Some(keys) = text.strip_prefix(KEYS_PREFIX) {
            let keys: Result<Vec<Key>, String> = keys
                .split('+')
                .map(|k| cabbie_config::chord::parse_key(k).map_err(|e| e.to_string()))
                .collect();
            return keys.map(Step::Keys).map_err(|e| format!("`{text}`: {e}"));
        }
        text.parse()
            .map(Step::Combo)
            .map_err(|e| format!("`{text}`: {e}"))
    }

    /// Parses `--kbtype`: a type name, or `pc`.
    pub fn keyboard(text: &str) -> Result<Keyboard, String> {
        if text == "pc" {
            return Ok(Keyboard::Pc);
        }
        KbType::from_name(text).map(Keyboard::Type).ok_or_else(|| {
            format!(
                "unknown keyboard type `{text}`; expected apple, windows, ibm, chromebook or pc"
            )
        })
    }

    /// Parses `--setting name=value`.
    pub fn setting(text: &str) -> Result<(Setting, SettingValue), String> {
        let (name, value) = split(text, "--setting")?;
        let setting =
            Setting::from_name(name).ok_or_else(|| format!("unknown setting `{name}`"))?;
        let parsed = match setting.choices() {
            Some(_) => setting.choice(value),
            None => bool_of(value).map(SettingValue::Bool),
        };
        parsed
            .ok_or_else(|| {
                let expected = setting
                    .choices()
                    .map_or("true or false".into(), |c| c.join(", "));
                format!("`{value}` is not a value of `{name}`; expected {expected}")
            })
            .map(|v| (setting, v))
    }

    /// Parses `--feature name=on|off`.
    pub fn feature(text: &str) -> Result<(Feature, bool), String> {
        let (name, value) = split(text, "--feature")?;
        let feature =
            Feature::from_name(name).ok_or_else(|| format!("unknown feature `{name}`"))?;
        match value {
            "on" => Ok((feature, true)),
            "off" => Ok((feature, false)),
            _ => Err(format!("`--feature {text}`: expected on or off")),
        }
    }

    /// Parses `--state name=value`; the value is checked against the
    /// config when the scenario runs.
    pub fn state_entry(text: &str) -> Result<(String, String), String> {
        split(text, "--state").map(|(n, v)| (n.to_owned(), v.to_owned()))
    }

    /// Parses `on` / `off` for `--numlock` and `--capslock`.
    pub fn switch(flag: &str, text: &str) -> Result<bool, String> {
        match text {
            "on" => Ok(true),
            "off" => Ok(false),
            _ => Err(format!("`{flag} {text}`: expected on or off")),
        }
    }
}

fn split<'a>(text: &'a str, flag: &str) -> Result<(&'a str, &'a str), String> {
    text.split_once('=')
        .ok_or_else(|| format!("`{flag} {text}`: expected name=value"))
}

pub(super) fn bool_of(text: &str) -> Option<bool> {
    match text {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}
