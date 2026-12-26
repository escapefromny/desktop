//! A GMenuModel item's target with its GVariant type (RB-6). The type
//! travels with the target from the fetched item to activation, so a
//! target is passed to the app only as the value the item gave: the
//! string '2' is never sent as an int32 2.
//!
//! The id writes it as GTK writes a detailed action name: a string after
//! `::` (`win.mode::basic`), any other basic type in parentheses as
//! GVariant text with its type keyword (`win.zoom(int32 2)`,
//! `win.sci(boolean true)`), as `g_variant_parse` reads it.

use zbus::zvariant::OwnedValue;

use crate::actions::action_name_is_valid;
use crate::actions::value::{parse_target, target_text};

/// The GVariant type keywords of the basic types a target can have.
const KEYWORDS: [(&str, &str); 10] = [
    ("s", "string"),
    ("b", "boolean"),
    ("y", "byte"),
    ("n", "int16"),
    ("q", "uint16"),
    ("i", "int32"),
    ("u", "uint32"),
    ("x", "int64"),
    ("t", "uint64"),
    ("d", "double"),
];

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    /// Its GVariant type (`s`, `i`, ...), always a basic one.
    pub(crate) sig: String,
    /// Its value as text (`actions::value::target_text`).
    pub(crate) text: String,
}

impl Target {
    /// A string target.
    pub(crate) fn string(text: &str) -> Self {
        Target { sig: "s".into(), text: text.into() }
    }

    /// The target of a GMenuModel item; None for a type snake cannot pass
    /// on (a container, a variant, a float that is not finite).
    pub(crate) fn of(value: &OwnedValue) -> Option<Self> {
        Some(Target { sig: value.value_signature().to_string(), text: target_text(value)? })
    }

    /// The value the app gets as the parameter: the target read as its own
    /// type, whatever the action takes now.
    pub(crate) fn value(&self) -> Option<OwnedValue> {
        parse_target(&self.sig, &self.text)
    }

    /// The detailed name of `action` with this target.
    pub(crate) fn detailed(&self, action: &str) -> String {
        match self.sig.as_str() {
            "s" => format!("{action}::{}", self.text),
            sig => format!("{action}({} {})", keyword(sig), self.text),
        }
    }
}

/// A detailed name as `Target::detailed` writes it, split into the action
/// name and its target. None when it is malformed: an invalid name, an
/// unknown keyword, a string in parentheses, or text that is not a value
/// of the type it names as `Target::detailed` writes it (`int32 01`,
/// `double inf`).
pub(crate) fn split(detailed: &str) -> Option<(&str, Option<Target>)> {
    let (name, target) = if let Some((name, text)) = detailed.split_once("::") {
        (name, Some(Target::string(text)))
    } else if let Some((name, typed)) = detailed.strip_suffix(')').and_then(|d| d.split_once('(')) {
        let (word, text) = typed.split_once(' ')?;
        let sig = KEYWORDS.iter().find(|(_, w)| *w == word).map(|(s, _)| *s).filter(|s| *s != "s")?;
        let target = Target { sig: sig.into(), text: text.into() };
        if target.value().and_then(|v| target_text(&v)).as_deref() != Some(text) {
            return None;
        }
        (name, Some(target))
    } else {
        (detailed, None)
    };
    (action_name_is_valid(name) && name.contains('.')).then_some((name, target))
}

fn keyword(sig: &str) -> &'static str {
    KEYWORDS.iter().find(|(s, _)| *s == sig).map_or("string", |(_, w)| w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

    fn ov<'a>(v: impl Into<Value<'a>>) -> OwnedValue {
        OwnedValue::try_from(v.into()).unwrap()
    }

    #[test]
    fn a_target_is_written_as_gtk_writes_a_detailed_name() {
        let detailed = |v: OwnedValue| Target::of(&v).unwrap().detailed("win.a");
        assert_eq!(detailed(ov("basic")), "win.a::basic");
        assert_eq!(detailed(ov("")), "win.a::");
        assert_eq!(detailed(ov("2")), "win.a::2");
        assert_eq!(detailed(ov(2i32)), "win.a(int32 2)");
        assert_eq!(detailed(ov(-2i32)), "win.a(int32 -2)");
        assert_eq!(detailed(ov(true)), "win.a(boolean true)");
        assert_eq!(detailed(ov(7u8)), "win.a(byte 7)");
        assert_eq!(detailed(ov(7i16)), "win.a(int16 7)");
        assert_eq!(detailed(ov(7u16)), "win.a(uint16 7)");
        assert_eq!(detailed(ov(7u32)), "win.a(uint32 7)");
        assert_eq!(detailed(ov(7i64)), "win.a(int64 7)");
        assert_eq!(detailed(ov(7u64)), "win.a(uint64 7)");
        assert_eq!(detailed(ov(2.5f64)), "win.a(double 2.5)");
        for unsupported in [ov((1u32, 2u32)), ov(vec!["a"]), ov(f64::NAN), ov(f64::INFINITY)] {
            assert_eq!(Target::of(&unsupported), None, "{unsupported:?}");
        }
    }

    #[test]
    fn every_target_reads_back_as_the_same_typed_value() {
        for v in [ov("basic"), ov(""), ov("a::b"), ov("(int32 2)"), ov("2"), ov(2i32), ov(i32::MIN), ov(false), ov(255u8), ov(i16::MIN), ov(u16::MAX), ov(u32::MAX), ov(i64::MIN), ov(u64::MAX), ov(0.1f64), ov(-1e300f64)] {
            let t = Target::of(&v).unwrap();
            let detailed = t.detailed("win.a");
            let (name, back) = split(&detailed).unwrap();
            assert_eq!((name, back.as_ref()), ("win.a", Some(&t)), "{v:?}");
            assert_eq!(back.unwrap().value().as_ref(), Some(&v), "{v:?}");
        }
        // The string '2' and the int32 2 are two targets.
        assert_ne!(Target::of(&ov("2")), Target::of(&ov(2i32)));
        assert_eq!(split("win.a::2").unwrap().1.unwrap().value(), Some(ov("2")));
    }

    #[test]
    fn malformed_detailed_names_are_refused() {
        assert_eq!(split("app.quit"), Some(("app.quit", None)));
        for bad in [
            "",
            "quit",
            "app.qu it",
            "bad name::x",
            "win.a(int32 x)",
            "win.a(int32 2",
            "win.a(int32)",
            "win.a(int32  2)",
            "win.a(int33 2)",
            "win.a(string x)",
            "win.a(byte 256)",
            "win.a(boolean yes)",
            "win.a(double inf2)",
            "win.a(double inf)",
            "win.a(double NaN)",
            "win.a(int32 01)",
            "win.a(int32 +1)",
            "win.a(double 1.0)",
            "(int32 2)",
            "win.a(int32 2) ",
        ] {
            assert_eq!(split(bad), None, "{bad:?}");
        }
    }
}
