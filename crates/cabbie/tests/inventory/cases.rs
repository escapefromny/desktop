//! Reads the generated `.cases` files (format: tools/inventory-tests/README.md).

use std::fs;
use std::path::Path;

/// One generated case.
#[derive(Debug, Default)]
pub struct Case {
    pub id: String,
    /// `file:line` of its `case` line.
    pub at: String,
    pub note: Option<String>,
    pub app: String,
    pub title: String,
    pub kbtype: String,
    pub desktop: String,
    pub distro: String,
    pub desktop_version: Option<u32>,
    pub settings: Vec<String>,
    pub features: Vec<String>,
    pub state: Vec<(String, String)>,
    pub taps: usize,
    /// (step, expected output tokens joined by `, `; empty for none).
    pub steps: Vec<(String, String)>,
    pub state_after: Vec<(String, String)>,
    /// The deciding keymap entry's action, as the report's `keymap:` line
    /// writes it; keymap row cases only.
    pub action: Option<String>,
}

/// Undoes the generator's escapes: `\\` and `\u{hex}`.
pub fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('u') => {
                assert_eq!(chars.next(), Some('{'), "bad escape in `{text}`");
                let hex: String = chars.by_ref().take_while(|&c| c != '}').collect();
                let code = u32::from_str_radix(&hex, 16).expect("hex escape");
                out.push(char::from_u32(code).expect("a character"));
            }
            other => panic!("bad escape `\\{other:?}` in `{text}`"),
        }
    }
    out
}

fn pair(text: &str, at: &str) -> (String, String) {
    let (k, v) = text
        .split_once('=')
        .unwrap_or_else(|| panic!("{at}: expected name=value, found `{text}`"));
    (k.to_owned(), unescape(v))
}

/// Every case in `path`, in file order. Panics on a malformed file: a
/// broken generator must fail the build, not run fewer cases.
pub fn read(path: &Path) -> Vec<Case> {
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut cases = Vec::new();
    let mut cur: Option<Case> = None;
    let mut pending_step: Option<String> = None;
    for (n, line) in text.lines().enumerate() {
        let at = format!("{name}:{}", n + 1);
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        if word == "case" {
            assert!(cur.is_none(), "{at}: `case` inside a case");
            cur = Some(Case {
                id: rest.to_owned(),
                at: at.clone(),
                kbtype: "apple".into(),
                taps: 1,
                ..Case::default()
            });
            continue;
        }
        let c = cur
            .as_mut()
            .unwrap_or_else(|| panic!("{at}: `{word}` outside a case"));
        match word {
            "note" => c.note = Some(unescape(rest)),
            "app" => c.app = unescape(rest),
            "title" => c.title = unescape(rest),
            "kbtype" => c.kbtype = rest.to_owned(),
            "desktop" => c.desktop = unescape(rest),
            "distro" => c.distro = unescape(rest),
            "desktop_version" => c.desktop_version = Some(rest.parse().expect(&at)),
            "setting" => c.settings.push(unescape(rest)),
            "feature" => c.features.push(rest.to_owned()),
            "state" => c.state.push(pair(rest, &at)),
            "taps" => c.taps = rest.parse().expect(&at),
            "step" => {
                assert!(pending_step.is_none(), "{at}: two steps without `expect`");
                pending_step = Some(rest.to_owned());
            }
            "expect" => {
                let step = pending_step
                    .take()
                    .unwrap_or_else(|| panic!("{at}: `expect` with no step"));
                let want = if rest == "none" { "" } else { rest };
                c.steps.push((step, unescape(want)));
            }
            "state_after" => c.state_after.push(pair(rest, &at)),
            "action" => {
                assert!(c.action.is_none(), "{at}: two `action` lines");
                c.action = Some(unescape(rest));
            }
            "end" => {
                assert!(pending_step.is_none(), "{at}: step without `expect`");
                let c = cur.take().unwrap();
                assert!(!c.app.is_empty(), "{}: case without `app`", c.at);
                assert!(!c.steps.is_empty(), "{}: case without steps", c.at);
                cases.push(c);
            }
            other => panic!("{at}: unknown line `{other}`"),
        }
    }
    assert!(cur.is_none(), "{name}: last case has no `end`");
    cases
}
