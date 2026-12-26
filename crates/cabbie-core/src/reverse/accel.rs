//! GTK accelerator strings (`<Primary><Shift>z`, `<Control>question`,
//! `F11`) as the chord they make an app see.
//!
//! The rules follow `gtk_accelerator_parse`, checked against GTK 4.22 and
//! GTK 3.24 on this machine through their introspection bindings:
//!
//! - An accelerator is zero or more `<modifier>` tokens and then one keysym
//!   name, with nothing else around them (no spaces). A token is matched
//!   ignoring ASCII case; a modifier may repeat.
//! - `<Primary>`, `<Control>`, `<Ctrl>` and `<Ctl>` are Control (Primary
//!   is Control on Linux); `<Shift>` and `<Shft>` are Shift; `<Alt>` is
//!   Alt, and so is GTK 3's `<Mod1>` (GTK 4 refuses `<Mod1>`; cabbie takes
//!   it for GTK 3 apps); `<Super>` is Super. `<Meta>` and `<Hyper>` parse
//!   in GTK but are modifiers cabbie never emits; GTK 3's `<Release>` and
//!   `<Mod2>`–`<Mod5>` are not key chords. Any other token is an error.
//! - The keysym name is case-sensitive (`Page_Up`, `Return`), with GDK's
//!   aliases ([`keysyms`](super::keysyms)). GTK lowers the keyval, so `W`
//!   is `w` and adds no Shift.
//! - A keysym on the shifted level of the US layout (`question`, `plus`,
//!   `exclam`, `ISO_Left_Tab`) is its key with Shift added, which is how
//!   it reaches the app; `<Shift>` with it changes nothing.
//! - With no keysym (`<Primary>` alone, or the empty string) GTK parses
//!   an accelerator with no key, which no key chord makes.

use std::fmt;

use cabbie_config::{Mods, OutputChord, OutputMod};

use super::keysyms;

/// Why an accelerator has no chord.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccelError {
    /// GTK would refuse it: a stray character, or an unclosed or unknown
    /// `<…>` token.
    Invalid(String),
    /// A keysym name that is not in cabbie's table: one GTK does not know,
    /// or one the US layout does not type ([`keysyms`](super::keysyms)).
    UnknownKeysym(String),
    /// GTK takes it, but cabbie cannot emit it: what it names.
    Unproducible(String),
}

impl fmt::Display for AccelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AccelError::Invalid(why) => write!(f, "not a GTK accelerator: {why}"),
            AccelError::UnknownKeysym(name) => write!(f, "no US-layout key types `{name}`"),
            AccelError::Unproducible(what) => write!(f, "cabbie cannot type {what}"),
        }
    }
}

impl std::error::Error for AccelError {}

/// What one `<…>` token means.
enum Token {
    Mod(OutputMod),
    /// GTK knows it, but it is not a modifier cabbie emits.
    Foreign,
}

fn token(name: &str) -> Option<Token> {
    let is = |n: &str| name.eq_ignore_ascii_case(n);
    let m = if ["Primary", "Control", "Ctrl", "Ctl"].into_iter().any(is) {
        OutputMod::Ctrl
    } else if is("Shift") || is("Shft") {
        OutputMod::Shift
    } else if is("Alt") || is("Mod1") {
        OutputMod::Alt
    } else if is("Super") {
        OutputMod::Super
    } else if ["Meta", "Hyper", "Release", "Mod2", "Mod3", "Mod4", "Mod5"]
        .into_iter()
        .any(is)
    {
        return Some(Token::Foreign);
    } else {
        return None;
    };
    Some(Token::Mod(m))
}

/// The chord accelerator `accel` makes the app see on the US layout.
pub fn parse(accel: &str) -> Result<OutputChord, AccelError> {
    let invalid = |why: String| Err(AccelError::Invalid(why));
    let mut mods = Mods::EMPTY;
    let mut foreign = None;
    let mut rest = accel;
    while let Some(after) = rest.strip_prefix('<') {
        let Some(end) = after.find('>') else {
            return invalid(format!("`{accel}` has an unclosed `<`"));
        };
        let name = &after[..end];
        match token(name) {
            Some(Token::Mod(m)) => {
                mods.insert(m);
            }
            Some(Token::Foreign) => foreign = Some(name.to_owned()),
            None => return invalid(format!("unknown modifier `<{name}>`")),
        }
        rest = &after[end + 1..];
    }
    if rest.is_empty() {
        return Err(AccelError::Unproducible(format!(
            "`{accel}`, which names no key"
        )));
    }
    let Some(place) = keysyms::place(rest) else {
        return Err(AccelError::UnknownKeysym(rest.to_owned()));
    };
    if let Some(name) = foreign {
        return Err(AccelError::Unproducible(format!("`<{name}>`")));
    }
    if place.shift {
        mods.insert(OutputMod::Shift);
    }
    Ok(OutputChord {
        mods,
        key: place.key,
    })
}
