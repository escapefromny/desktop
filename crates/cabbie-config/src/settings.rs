//! Settings (keys.md, Features and settings): typed values with the spec's
//! defaults, plus name-based access for `when.setting` and D-Bus.

#[cfg(test)]
mod tests;

use std::fmt;

use crate::context::KbType;

named_enum! {
    /// What CapsLock does.
    pub enum CapslockMode {
        Caps = "caps",
        CapsAndCmd = "caps_and_cmd",
        Cmd = "cmd",
        EscAndCmd = "esc_and_cmd",
        EscAndLctrl = "esc_and_lctrl",
        EscAndLctrlRoleSwap = "esc_and_lctrl_role_swap",
        LctrlRoleSwap = "lctrl_role_swap",
    }
}

named_enum! {
    /// Which Option-character layout is active.
    pub enum OptionChars {
        Off = "off",
        Us = "us",
        Abc = "abc",
    }
}

named_enum! {
    /// A keyboard type forced for every device, or `auto`.
    pub enum KbtypeOverride {
        Auto = "auto",
        Apple = "apple",
        Windows = "windows",
        Ibm = "ibm",
        Chromebook = "chromebook",
    }
}

impl KbtypeOverride {
    /// The forced type, or `None` for `auto`.
    pub const fn forced(self) -> Option<KbType> {
        match self {
            Self::Auto => None,
            Self::Apple => Some(KbType::Apple),
            Self::Windows => Some(KbType::Windows),
            Self::Ibm => Some(KbType::Ibm),
            Self::Chromebook => Some(KbType::Chromebook),
        }
    }
}

named_enum! {
    /// Whether PC keyboards map by key label or by position.
    pub enum PcLayout {
        Label = "label",
        Position = "position",
    }
}

named_enum! {
    /// The name of a setting.
    pub enum Setting {
        CapslockMode = "capslock_mode",
        OptionChars = "option_chars",
        ForcedNumpad = "forced_numpad",
        AltgrOnMenuKey = "altgr_on_menu_key",
        MediaArrowsFix = "media_arrows_fix",
        MultiLang = "multi_lang",
        EnterIsCmd = "enter_is_cmd",
        LCmdTapIsSuper = "l_cmd_tap_is_super",
        LOptTapIsSuper = "l_opt_tap_is_super",
        SublimeInVscode = "sublime_in_vscode",
        KbtypeOverride = "kbtype_override",
        PcLayout = "pc_layout",
    }
}

/// A setting's value: a bool, or the name of one of its choices.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SettingValue {
    Bool(bool),
    Choice(&'static str),
}

impl fmt::Display for SettingValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool(b) => write!(f, "{b}"),
            Self::Choice(c) => f.write_str(c),
        }
    }
}

impl Setting {
    /// The allowed choice names, or `None` for a bool setting.
    pub fn choices(self) -> Option<&'static [&'static str]> {
        match self {
            Self::CapslockMode => Some(CapslockMode::NAMES),
            Self::OptionChars => Some(OptionChars::NAMES),
            Self::KbtypeOverride => Some(KbtypeOverride::NAMES),
            Self::PcLayout => Some(PcLayout::NAMES),
            _ => None,
        }
    }

    /// The value for choice `name`, if this setting has that choice.
    pub fn choice(self, name: &str) -> Option<SettingValue> {
        self.choices()?
            .iter()
            .find(|&&c| c == name)
            .map(|&c| SettingValue::Choice(c))
    }
}

/// Why [`Settings::set`] refused a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingError {
    pub setting: Setting,
    pub value: SettingValue,
}

impl fmt::Display for SettingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.setting.choices() {
            Some(choices) => write!(
                f,
                "`{}` is not a value of `{}`; expected one of: {}",
                self.value,
                self.setting,
                choices.join(", ")
            ),
            None => write!(
                f,
                "`{}` takes true or false, not `{}`",
                self.setting, self.value
            ),
        }
    }
}

impl std::error::Error for SettingError {}

/// Every setting's value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    pub capslock_mode: CapslockMode,
    pub option_chars: OptionChars,
    pub forced_numpad: bool,
    pub altgr_on_menu_key: bool,
    pub media_arrows_fix: bool,
    pub multi_lang: bool,
    pub enter_is_cmd: bool,
    pub l_cmd_tap_is_super: bool,
    pub l_opt_tap_is_super: bool,
    pub sublime_in_vscode: bool,
    pub kbtype_override: KbtypeOverride,
    pub pc_layout: PcLayout,
}

impl Default for Settings {
    /// The spec's defaults.
    fn default() -> Self {
        Settings {
            capslock_mode: CapslockMode::Caps,
            option_chars: OptionChars::Us,
            forced_numpad: true,
            altgr_on_menu_key: true,
            media_arrows_fix: false,
            multi_lang: false,
            enter_is_cmd: false,
            l_cmd_tap_is_super: false,
            l_opt_tap_is_super: false,
            sublime_in_vscode: false,
            kbtype_override: KbtypeOverride::Auto,
            pc_layout: PcLayout::Label,
        }
    }
}

impl Settings {
    /// The current value of `setting`.
    pub fn get(&self, setting: Setting) -> SettingValue {
        use SettingValue::{Bool, Choice};
        match setting {
            Setting::CapslockMode => Choice(self.capslock_mode.name()),
            Setting::OptionChars => Choice(self.option_chars.name()),
            Setting::ForcedNumpad => Bool(self.forced_numpad),
            Setting::AltgrOnMenuKey => Bool(self.altgr_on_menu_key),
            Setting::MediaArrowsFix => Bool(self.media_arrows_fix),
            Setting::MultiLang => Bool(self.multi_lang),
            Setting::EnterIsCmd => Bool(self.enter_is_cmd),
            Setting::LCmdTapIsSuper => Bool(self.l_cmd_tap_is_super),
            Setting::LOptTapIsSuper => Bool(self.l_opt_tap_is_super),
            Setting::SublimeInVscode => Bool(self.sublime_in_vscode),
            Setting::KbtypeOverride => Choice(self.kbtype_override.name()),
            Setting::PcLayout => Choice(self.pc_layout.name()),
        }
    }

    /// Sets `setting` to `value`, refusing a value of the wrong kind or an
    /// unknown choice. On error nothing changes.
    pub fn set(&mut self, setting: Setting, value: SettingValue) -> Result<(), SettingError> {
        use SettingValue::{Bool, Choice};
        let error = || SettingError { setting, value };
        match (setting, value) {
            (Setting::CapslockMode, Choice(c)) => {
                self.capslock_mode = CapslockMode::from_name(c).ok_or_else(error)?;
            }
            (Setting::OptionChars, Choice(c)) => {
                self.option_chars = OptionChars::from_name(c).ok_or_else(error)?;
            }
            (Setting::KbtypeOverride, Choice(c)) => {
                self.kbtype_override = KbtypeOverride::from_name(c).ok_or_else(error)?;
            }
            (Setting::PcLayout, Choice(c)) => {
                self.pc_layout = PcLayout::from_name(c).ok_or_else(error)?;
            }
            (Setting::ForcedNumpad, Bool(b)) => self.forced_numpad = b,
            (Setting::AltgrOnMenuKey, Bool(b)) => self.altgr_on_menu_key = b,
            (Setting::MediaArrowsFix, Bool(b)) => self.media_arrows_fix = b,
            (Setting::MultiLang, Bool(b)) => self.multi_lang = b,
            (Setting::EnterIsCmd, Bool(b)) => self.enter_is_cmd = b,
            (Setting::LCmdTapIsSuper, Bool(b)) => self.l_cmd_tap_is_super = b,
            (Setting::LOptTapIsSuper, Bool(b)) => self.l_opt_tap_is_super = b,
            (Setting::SublimeInVscode, Bool(b)) => self.sublime_in_vscode = b,
            _ => return Err(error()),
        }
        Ok(())
    }
}
