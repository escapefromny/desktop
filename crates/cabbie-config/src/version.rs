//! The `desktop_version` grammar.
//!
//! A requirement is one or more comparisons separated by `,`, all of which
//! must hold. A comparison is an optional operator and a major version
//! number: `"6"`, `"=6"` or `"==6"` (equal), `"!=6"`, `"<6"`, `"<=6"`,
//! `">6"`, `">=6"`. Spaces are allowed around operators and commas. So
//! `">=40, <45"` means 40 through 44.
//!
//! `desktop_version` takes one requirement or a list of them, any of which
//! may hold, like every other list in a `when` clause:
//! `["3", "40", "41"]` means exactly 3, 40 or 41. The version tested is the
//! desktop's major version; when it is unknown, no requirement holds.

use std::fmt;

/// A comparison operator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

/// One comparison against the major version.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Comparison {
    pub cmp: Cmp,
    pub major: u32,
}

impl Comparison {
    /// Whether `major` satisfies the comparison.
    pub fn matches(self, major: u32) -> bool {
        match self.cmp {
            Cmp::Eq => major == self.major,
            Cmp::Ne => major != self.major,
            Cmp::Lt => major < self.major,
            Cmp::Le => major <= self.major,
            Cmp::Gt => major > self.major,
            Cmp::Ge => major >= self.major,
        }
    }

    fn parse(text: &str) -> Option<Comparison> {
        let trimmed = text.trim();
        let ops = [
            ("<=", Cmp::Le),
            (">=", Cmp::Ge),
            ("==", Cmp::Eq),
            ("!=", Cmp::Ne),
            ("<", Cmp::Lt),
            (">", Cmp::Gt),
            ("=", Cmp::Eq),
        ];
        let (cmp, rest) = ops
            .iter()
            .find_map(|&(op, cmp)| trimmed.strip_prefix(op).map(|rest| (cmp, rest)))
            .unwrap_or((Cmp::Eq, trimmed));
        let digits = rest.trim_start();
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some(Comparison {
            cmp,
            major: digits.parse().ok()?,
        })
    }
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let op = match self.cmp {
            Cmp::Eq => "==",
            Cmp::Ne => "!=",
            Cmp::Lt => "<",
            Cmp::Le => "<=",
            Cmp::Gt => ">",
            Cmp::Ge => ">=",
        };
        write!(f, "{op}{}", self.major)
    }
}

/// Comparisons that must all hold.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct VersionReq(Vec<Comparison>);

impl VersionReq {
    /// Parses one requirement.
    pub fn parse(text: &str) -> Result<VersionReq, String> {
        text.split(',')
            .map(Comparison::parse)
            .collect::<Option<Vec<_>>>()
            .map(VersionReq)
            .ok_or_else(|| {
                format!(
                    "invalid desktop_version `{text}`; expected major versions with optional \
                     operators, such as \"<6\", \">=6\" or \">=40, <45\""
                )
            })
    }

    /// Whether `major` satisfies every comparison.
    pub fn matches(&self, major: u32) -> bool {
        self.0.iter().all(|c| c.matches(major))
    }

    /// The comparisons.
    pub fn comparisons(&self) -> &[Comparison] {
        &self.0
    }
}

impl fmt::Display for VersionReq {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, c) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{c}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(text: &str) -> VersionReq {
        VersionReq::parse(text).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn operators() {
        let cases = [
            ("6", Cmp::Eq),
            ("=6", Cmp::Eq),
            ("==6", Cmp::Eq),
            ("!=6", Cmp::Ne),
            ("<6", Cmp::Lt),
            ("<=6", Cmp::Le),
            (">6", Cmp::Gt),
            (">=6", Cmp::Ge),
            (" >= 6 ", Cmp::Ge),
        ];
        for (text, cmp) in cases {
            assert_eq!(
                req(text).comparisons(),
                [Comparison { cmp, major: 6 }],
                "{text}"
            );
        }
    }

    #[test]
    fn matching_at_the_boundary() {
        let table = [
            ("<6", [true, false, false]),
            ("<=6", [true, true, false]),
            (">6", [false, false, true]),
            (">=6", [false, true, true]),
            ("6", [false, true, false]),
            ("!=6", [true, false, true]),
            (">=6, <7", [false, true, false]),
            (">5,<=7", [false, true, true]),
            ("<5, >7", [false, false, false]),
        ];
        for (text, expected) in table {
            let r = req(text);
            assert_eq!(
                [r.matches(5), r.matches(6), r.matches(7)],
                expected,
                "{text}"
            );
        }
    }

    #[test]
    fn rejects_malformed() {
        for text in [
            "",
            "<",
            "six",
            "<6.1",
            "6.0",
            "=>6",
            "<<6",
            "-1",
            "< 6 x",
            "4294967296",
            ",",
            "6,",
            ">=40 <45",
            "6, , 7",
        ] {
            assert!(VersionReq::parse(text).is_err(), "{text:?} accepted");
        }
        assert!(
            VersionReq::parse("x")
                .unwrap_err()
                .contains("such as \"<6\"")
        );
    }

    #[test]
    fn display_is_canonical() {
        assert_eq!(req("=5").to_string(), "==5");
        assert_eq!(req(" < 6").to_string(), "<6");
        assert_eq!(req(">=40,<45").to_string(), ">=40, <45");
    }
}
