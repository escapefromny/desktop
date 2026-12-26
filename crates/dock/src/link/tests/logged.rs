//! What the log shows of a line the host sends that is rejected, however
//! long: one line with a short excerpt, after the hello (each class's
//! first) and as the first line (which ends the program). Every class's
//! detail comes from the program (its own text, numbers, field paths) or
//! from the line cut short, never from the line whole.
use super::*;
use crate::log::{self, SHOWN, sink::logged};

const MIB: usize = 1 << 20;

/// A line of each class, each with 1 MiB from the host in it (and, too
/// long, past the bound), and what its log line names.
fn huge() -> Vec<(Vec<u8>, &'static str)> {
    let x = "x".repeat(MIB);
    let mut not_utf8 = x.clone().into_bytes();
    not_utf8.push(0xff);
    vec![
        (vec![b'x'; crate::protocol::MAX_LINE_BYTES + 1], "too-long"),
        (not_utf8, "not-utf8"),
        ("[".repeat(MIB).into_bytes(), "too-deep"),
        (format!("{{\"{x}").into_bytes(), "bad-json"),
        (format!("\"{x}\"").into_bytes(), "not-object"),
        (format!("{{\"type\":1,\"{x}\":2}}").into_bytes(), "no-type"),
        (
            format!("{{\"type\":\"t{x}\"}}").into_bytes(),
            "unknown-type",
        ),
        (
            format!("{{\"{x}\":0,\"type\":\"\"}}").into_bytes(),
            "unknown-type",
        ),
        (
            format!("{{\"type\":\"tiles\",\"tiles\":\"{x}\"}}").into_bytes(),
            "bad-field",
        ),
        (
            format!("{{\"type\":\"launched\",\"key\":[\"{x}\"]}}").into_bytes(),
            "bad-field",
        ),
    ]
}

/// `out` is one line naming `class`, no longer than a log line of a host
/// string may be.
fn short(out: &str, class: &str) {
    assert_eq!(out.lines().count(), 1, "{class}: {}", log::shown(out));
    assert!(out.contains(class), "{class}: {}", log::shown(out));
    assert!(out.len() <= 2 * SHOWN, "{class}: {} bytes", out.len());
}

#[test]
fn a_rejected_line_of_any_length_is_logged_short_after_the_hello() {
    for (line, class) in huge() {
        // As the reader does with each line it rejects.
        let mut r = Rejections::default();
        let out = logged(|| {
            let e = decode_host(&line).unwrap_err();
            Rejections::log(r.reject(&e, &line));
        });
        short(&out, class);
        assert!(out.contains("rejected a line from the host"), "{out}");
    }
}

#[test]
fn a_rejected_first_line_of_any_length_is_logged_short() {
    for (line, class) in huge() {
        let mut text = line;
        text.push(b'\n');
        // As main does with the handshake's answer.
        let out = logged(
            || match handshake(&mut LineReader::new(Cursor::new(text))) {
                Start::Mismatch(why) => log::line(why),
                other => panic!("{class}: {other:?}"),
            },
        );
        short(&out, class);
    }
}

#[test]
fn an_unknown_type_shows_its_start() {
    let line = format!("{{\"type\":\"t{}\"}}", "y".repeat(MIB));
    let e = decode_host(line.as_bytes()).unwrap_err();
    let detail = e.to_string();
    assert!(detail.contains("has no message \"tyyy"), "{detail}");
    assert!(detail.ends_with('…') && detail.len() < SHOWN, "{detail}");
    // A type as long as any there is is shown whole.
    let e = decode_host(br#"{"type":"no-such-message-at-all"}"#).unwrap_err();
    assert_eq!(
        e.to_string(),
        r#"unknown-type: host to program has no message "no-such-message-at-all""#
    );
}

#[test]
fn a_rejected_line_shows_exactly_the_bytes_the_log_shows_of_any_host_string() {
    // PROTOCOL.md: at most 200 bytes of the line; the same bound as a host
    // string's, to the byte, at it and one past it.
    assert_eq!(SHOWN, 200);
    for (len, more) in [(SHOWN, ""), (SHOWN + 1, "…"), (MIB, "…")] {
        let line = vec![b'x'; len];
        let e = decode_host(&line).unwrap_err();
        let out = Rejections::default().reject(&e, &line).unwrap();
        let excerpt = format!(": {:?}{more}", "x".repeat(SHOWN));
        assert!(out.ends_with(&excerpt), "{len}: {}", log::shown(&out));
    }
}
