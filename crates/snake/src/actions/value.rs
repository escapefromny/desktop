//! An exported action's parameter and state: an item's target (text, as
//! curated menus and `x:` ids carry it) read as the action's parameter
//! type, and the checkmark or radio an action's state gives an item.

use zbus::zvariant::{OwnedValue, Value};

use crate::gmenu::ActionDesc;
use crate::menu::Toggle;

/// `text` as a value of the basic GVariant type `sig`. Strings are taken
/// as they are; numbers and booleans are parsed. Other types (containers,
/// variants) are not supported as targets.
pub(crate) fn parse_target(sig: &str, text: &str) -> Option<OwnedValue> {
    let value: Value = match sig {
        "s" => Value::from(text.to_string()),
        "b" => Value::from(text.parse::<bool>().ok()?),
        "y" => Value::from(text.parse::<u8>().ok()?),
        "n" => Value::from(text.parse::<i16>().ok()?),
        "q" => Value::from(text.parse::<u16>().ok()?),
        "i" => Value::from(text.parse::<i32>().ok()?),
        "u" => Value::from(text.parse::<u32>().ok()?),
        "x" => Value::from(text.parse::<i64>().ok()?),
        "t" => Value::from(text.parse::<u64>().ok()?),
        "d" => Value::from(text.parse::<f64>().ok()?),
        _ => return None,
    };
    OwnedValue::try_from(value).ok()
}

/// The text of a target value, as `parse_target` reads it back for the
/// value's own type: a string as it is, a number or boolean in decimal
/// (`5`, `true`). None for the types `parse_target` does not support.
pub(crate) fn target_text(value: &OwnedValue) -> Option<String> {
    let text = match &**value {
        Value::Str(s) => s.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::U8(n) => n.to_string(),
        Value::I16(n) => n.to_string(),
        Value::U16(n) => n.to_string(),
        Value::I32(n) => n.to_string(),
        Value::U32(n) => n.to_string(),
        Value::I64(n) => n.to_string(),
        Value::U64(n) => n.to_string(),
        Value::F64(n) if n.is_finite() => n.to_string(),
        _ => return None,
    };
    Some(text)
}

/// The parameter to activate the action with, given the item's target:
/// `Some(None)` for an action without a parameter and no target,
/// `Some(Some(v))` for a target that fits the parameter type, and None
/// when the two do not fit (a target for a parameterless action, a missing
/// target, or one that does not parse), so the action cannot be called.
pub(crate) fn parameter(desc: &ActionDesc, target: Option<&str>) -> Option<Option<OwnedValue>> {
    match (desc.param.as_str(), target) {
        ("", None) => Some(None),
        ("", Some(_)) | (_, None) => None,
        (sig, Some(text)) => parse_target(sig, text).map(Some),
    }
}

/// The toggle an item run by this action shows, as GTK's menus decide it:
/// with a target, a radio that is on when the state equals the target;
/// without one, a checkmark for a boolean state; nothing for a stateless
/// action or another state type.
pub(crate) fn toggle(desc: &ActionDesc, target: Option<&str>) -> Option<Toggle> {
    let state = desc.state.as_ref()?;
    match target {
        Some(text) => {
            let sig = state.value_signature().to_string();
            Some(Toggle::Radio(parse_target(&sig, text).as_ref() == Some(state)))
        }
        None => bool::try_from(state.clone()).ok().map(Toggle::Check),
    }
}
