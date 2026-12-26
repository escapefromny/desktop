//! What the pictures' log lines show of a path from the host: its start,
//! cut ([`log::shown`]), however long the path.
use super::*;
use crate::log::{self, SHOWN, sink::logged};

/// `start` and then 1 MiB.
fn long(start: &str) -> String {
    format!("{start}{}", "x".repeat(1 << 20))
}

/// `out` is one line that shows `start`, and no more of the string than a
/// log line shows.
fn cut(out: &str, start: &str) {
    assert_eq!(out.lines().count(), 1, "{:?}", log::shown(out));
    assert!(out.contains(start), "{:?}", log::shown(out));
    assert!(out.len() <= 2 * SHOWN, "{} bytes", out.len());
}

#[test]
fn an_icon_path_of_any_length_is_logged_cut() {
    let relative = long("relative/");
    let out = logged(|| assert!(load(&relative, 16, false).is_none()));
    cut(&out, "\"relative/xx");
    assert!(out.contains("not an absolute path"));
    let absolute = long("/nonexistent/");
    let out = logged(|| assert!(load(&absolute, 16, false).is_none()));
    cut(&out, "\"/nonexistent/xx");
    assert!(out.contains("could not draw the icon"));
}

#[test]
fn a_face_path_of_any_length_is_logged_cut() {
    let face = |icon: &str| Face::Icon {
        icon: icon.into(),
        glyph: None,
        dimmed: false,
    };
    let path = long("/no face/");
    let out = logged(|| assert!(stack_face(&face(&path), 16).is_some()));
    cut(&out, "\"/no face/xx");
    let glyph = Face::Icon {
        icon: String::new(),
        glyph: Some(Layer {
            icon: long("/no glyph/"),
            x: 0.0,
            y: 0.0,
            size: 500.0,
            rotation: 0.0,
        }),
        dimmed: false,
    };
    let out = logged(|| assert!(stack_face(&glyph, 16).is_some()));
    cut(&out, "\"/no glyph/xx");
}

#[test]
fn what_an_icon_file_says_is_wrong_is_logged_cut() {
    // An SVG's parse error names what it found, from the file: here a
    // closing tag 1 MiB long.
    let s = Scratch::new("logged-svg");
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg'><a></{}>",
        "b".repeat(1 << 20)
    );
    let path = s.file("long.svg", svg.as_bytes());
    let out = logged(|| assert!(load(&path, 16, false).is_none()));
    cut(&out, "could not draw the icon");
    assert!(out.contains("bbbb"), "{out}");
    let face = Face::Icon {
        icon: path,
        glyph: None,
        dimmed: false,
    };
    let out = logged(|| assert!(stack_face(&face, 16).is_some()));
    cut(&out, "could not draw the icon");
}
