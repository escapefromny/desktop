//! The chord grammar shared by both sides, and the left side's raw tokens.

use std::fmt;
use std::str::FromStr;

use super::{ChordError, InputCombo, OutputChord, OutputMod, Role, unknown_key};
use crate::keys::Key;

/// The prefix of a raw-modifier token on the left side (`RawCtrl`).
pub(crate) const RAW_PREFIX: &str = "Raw";

/// The output modifiers a raw token can name: a raw key emits itself, and
/// AltGr is Right Alt, which `RawAlt` already covers.
pub(crate) const RAW_MODS: [OutputMod; 4] = [
    OutputMod::Ctrl,
    OutputMod::Alt,
    OutputMod::Shift,
    OutputMod::Super,
];

/// One modifier name on the left side: a role, or a raw modifier key held
/// outside the role system (inventory gap G3).
#[derive(Clone, Copy, PartialEq, Eq)]
enum InputMod {
    Role(Role),
    Raw(OutputMod),
}

impl fmt::Display for InputMod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Role(r) => write!(f, "{r}"),
            Self::Raw(m) => write!(f, "{RAW_PREFIX}{m}"),
        }
    }
}

/// The raw modifier a `Raw…` token names, ignoring ASCII case: `RawCtrl`
/// is [`OutputMod::Ctrl`]. `RawAltGr` is not a token.
pub fn raw_mod(name: &str) -> Option<OutputMod> {
    let prefix = name.get(..RAW_PREFIX.len())?;
    if !prefix.eq_ignore_ascii_case(RAW_PREFIX) {
        return None;
    }
    let m = OutputMod::from_name_ignore_case(&name[RAW_PREFIX.len()..])?;
    RAW_MODS.contains(&m).then_some(m)
}

fn raw_names() -> String {
    RAW_MODS
        .iter()
        .map(|m| format!("{RAW_PREFIX}{m}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Splits `text` on `-` into (offset, part) pairs.
fn parts(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if c == '-' {
            out.push((start, &text[start..i]));
            start = i + 1;
        }
    }
    out.push((start, &text[start..]));
    out
}

/// The shared chord grammar. `modifier` resolves a modifier name;
/// `wrong_side` explains a name that belongs to the other side.
fn parse_chord<M: Copy + PartialEq + fmt::Display>(
    text: &str,
    modifier: impl Fn(&str) -> Option<M>,
    wrong_side: impl Fn(&str) -> Option<String>,
    conflict: impl Fn(M, M) -> Option<String>,
) -> Result<(Vec<M>, Key), ChordError> {
    if text.is_empty() {
        return Err(ChordError::new(0, "empty chord".into()));
    }
    let parts = parts(text);
    if let Some(&(offset, _)) = parts.iter().find(|(_, p)| p.is_empty()) {
        return Err(ChordError::new(
            offset,
            format!("empty name in chord `{text}` (a stray `-`)"),
        ));
    }
    let (&(key_offset, key_name), mods) = parts.split_last().expect("split yields one part");
    let mut found: Vec<M> = Vec::new();
    for &(offset, name) in mods {
        let Some(m) = modifier(name) else {
            let reason = wrong_side(name).unwrap_or_else(|| {
                if Key::from_name(name).is_some() {
                    format!("`{name}` is a key; only the last name in a chord is a key")
                } else {
                    format!("unknown modifier `{name}`")
                }
            });
            return Err(ChordError::new(offset, reason));
        };
        if found.contains(&m) {
            return Err(ChordError::new(offset, format!("`{name}` appears twice")));
        }
        if let Some(reason) = found.iter().find_map(|&earlier| conflict(earlier, m)) {
            return Err(ChordError::new(offset, reason));
        }
        found.push(m);
    }
    let key = Key::from_name(key_name).ok_or_else(|| {
        let reason = if modifier(key_name).is_some() || wrong_side(key_name).is_some() {
            format!("`{key_name}` is a modifier; a chord must end with a key name")
        } else {
            unknown_key(key_name)
        };
        ChordError::new(key_offset, reason)
    })?;
    Ok((found, key))
}

fn input_mod(name: &str) -> Option<InputMod> {
    Role::from_name_ignore_case(name)
        .map(InputMod::Role)
        .or_else(|| raw_mod(name).map(InputMod::Raw))
}

/// Why a left-side name is not a role or raw token, when it is close to one.
fn input_wrong_side(name: &str) -> Option<String> {
    if let Some(m) = OutputMod::from_name_ignore_case(name) {
        return Some(format!(
            "`{m}` is an output modifier; the left side uses roles ({}) or raw keys ({})",
            Role::names_list(),
            raw_names()
        ));
    }
    let prefix = name.get(..RAW_PREFIX.len())?;
    prefix.eq_ignore_ascii_case(RAW_PREFIX).then(|| {
        format!(
            "unknown raw modifier `{name}`; expected one of: {}",
            raw_names()
        )
    })
}

impl FromStr for InputCombo {
    type Err = ChordError;

    fn from_str(text: &str) -> Result<Self, ChordError> {
        let (mods, key) = parse_chord(text, input_mod, input_wrong_side, |a, b| match (a, b) {
            (InputMod::Role(a), InputMod::Role(b)) if a.base() == b.base() => {
                let base = a.base();
                Some(format!(
                    "`{a}` and `{b}` are both {base}; a combo names one of {base}, L{base} or R{base}"
                ))
            }
            _ => None,
        })?;
        let mut combo = InputCombo {
            roles: super::Roles::EMPTY,
            raw: super::Mods::EMPTY,
            key,
        };
        for m in mods {
            match m {
                InputMod::Role(r) => combo.roles.insert(r),
                InputMod::Raw(m) => combo.raw.insert(m),
            };
        }
        Ok(combo)
    }
}

impl FromStr for OutputChord {
    type Err = ChordError;

    fn from_str(text: &str) -> Result<Self, ChordError> {
        let (mods, key) = parse_chord(
            text,
            OutputMod::from_name_ignore_case,
            |name| {
                let what = match (Role::from_name_ignore_case(name), raw_mod(name)) {
                    (Some(r), _) => format!("`{r}` is a role"),
                    (_, Some(m)) => format!("`{RAW_PREFIX}{m}` is a raw input key"),
                    _ => return None,
                };
                Some(format!(
                    "{what}; the right side uses output modifiers ({})",
                    OutputMod::names_list()
                ))
            },
            |_, _| None,
        )?;
        Ok(OutputChord {
            mods: mods.into_iter().collect(),
            key,
        })
    }
}
