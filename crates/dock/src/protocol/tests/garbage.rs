//! Garbage of every kind: decoding returns, never panics, and whatever it
//! accepts encodes back to the same message.
use serde_json::Value;

use super::support::{cases, reencode};
use crate::protocol::{MAX_LINE_BYTES, Reject, decode_host, decode_program};

/// xorshift64*: the same garbage every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Decodes in both directions; anything accepted must round-trip.
fn survive(bytes: &[u8]) -> Vec<Result<(), Reject>> {
    ["host", "program"]
        .iter()
        .map(|from| reencode(from, bytes).map(|_| ()).map_err(|e| e.reject))
        .collect()
}

#[test]
fn random_bytes() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..20_000 {
        let len = rng.below(48);
        let bytes: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        survive(&bytes);
    }
}

#[test]
fn random_json_tokens() {
    const TOKENS: [&str; 34] = [
        "{",
        "}",
        "[",
        "]",
        ":",
        ",",
        "\"",
        "\"type\"",
        "\"close\"",
        "\"tiles\"",
        "\"hello\"",
        "\"key\"",
        "\"version\"",
        "\"place\"",
        "\"gap\"",
        "\"kind\"",
        "\"app\"",
        "\"\\ud800\"",
        "\"\\u00e9\"",
        "1",
        "-1",
        "0.5",
        "1e400",
        "-0",
        "4294967296",
        "true",
        "false",
        "null",
        " ",
        "\r",
        "\u{feff}",
        "\\",
        "\"\\\"\"",
        "NaN",
    ];
    let mut rng = Rng(42);
    let mut accepted = 0;
    for _ in 0..30_000 {
        let mut line = String::from(if rng.below(2) == 0 { "{\"type\":" } else { "" });
        for _ in 0..rng.below(24) {
            line.push_str(TOKENS[rng.below(TOKENS.len())]);
        }
        accepted += survive(line.as_bytes())
            .iter()
            .filter(|r| r.is_ok())
            .count();
    }
    // Most soup is rejected; the point is that none of it panics.
    assert!(accepted < 30_000, "{accepted}");
}

#[test]
fn every_truncation_of_a_good_line_is_rejected() {
    for case in cases()
        .iter()
        .filter(|c| c.expect == "ok" && c.bytes.len() < 10_000)
    {
        for cut in 0..case.bytes.len() {
            let (head, rest) = case.bytes.split_at(cut);
            if rest.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            let got = reencode(&case.from, head);
            assert!(
                got.is_err(),
                "case {} cut at {cut} was accepted",
                case.number
            );
        }
    }
}

#[test]
fn every_byte_of_a_good_line_mutated() {
    for case in cases()
        .iter()
        .filter(|c| c.expect == "ok" && c.bytes.len() < 10_000)
    {
        for i in 0..case.bytes.len() {
            for b in [b'"', b'{', b']', b'\\', b'0', 0x00, 0xFF, b'x'] {
                let mut bytes = case.bytes.clone();
                bytes[i] = b;
                survive(&bytes);
            }
        }
    }
}

/// Every value in `v`, by path (`a.b[2]`), the message's `type` left out.
fn paths(v: &Value, at: String, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => map.iter().for_each(|(k, v)| {
            let p = if at.is_empty() {
                k.clone()
            } else {
                format!("{at}.{k}")
            };
            if p != "type" {
                out.push(p.clone());
            }
            paths(v, p, out);
        }),
        Value::Array(items) => items.iter().enumerate().for_each(|(i, v)| {
            let p = format!("{at}[{i}]");
            out.push(p.clone());
            paths(v, p, out);
        }),
        _ => {}
    }
}

fn set(v: &mut Value, path: &str, to: &Value) {
    let mut here = v;
    for part in path.split('.') {
        let (name, indices) = part
            .split_once('[')
            .map_or((part, ""), |(n, rest)| (n, rest));
        if !name.is_empty() {
            here = &mut here[name];
        }
        for index in indices.split('[').filter(|s| !s.is_empty()) {
            here = &mut here[index.trim_end_matches(']').parse::<usize>().unwrap()];
        }
    }
    *here = to.clone();
}

#[test]
fn every_field_of_every_good_line_given_every_wrong_type() {
    let wrong: Vec<Value> = serde_json::from_str(
        r#"[null, true, 0, -1, 1.5, 4294967296, "", "x", [], {}, [1], {"kind": "x"}]"#,
    )
    .unwrap();
    for case in cases()
        .iter()
        .filter(|c| c.expect == "ok" && c.canonical.is_none())
    {
        let good: Value = serde_json::from_slice(&case.bytes).unwrap();
        let mut all = vec![];
        paths(&good, String::new(), &mut all);
        for path in all {
            for w in &wrong {
                let mut v = good.clone();
                set(&mut v, &path, w);
                if let Err(e) = reencode(&case.from, v.to_string().as_bytes()) {
                    assert_eq!(
                        e.reject,
                        Reject::BadField,
                        "case {} {path} = {w}: {e}",
                        case.number
                    );
                    let at = e.at.unwrap();
                    assert!(
                        path.starts_with(&at) || at.starts_with(&path),
                        "case {} {path} = {w}: at {at}",
                        case.number
                    );
                }
            }
        }
    }
}

#[test]
fn huge_lines() {
    let max = MAX_LINE_BYTES;
    let reject = |bytes: Vec<u8>| decode_host(&bytes).unwrap_err().reject;
    assert_eq!(reject(vec![b'['; max]), Reject::TooDeep);
    assert_eq!(reject(vec![b'{'; max + 1]), Reject::TooLong);
    assert_eq!(
        reject(vec![b'1'; max]),
        Reject::BadJson,
        "a number out of range"
    );
    assert_eq!(reject(vec![b' '; max]), Reject::BadJson);
    assert_eq!(reject(vec![b'"'; max]), Reject::BadJson);
    let mut nested = b"{\"type\":\"close\",\"x\":".to_vec();
    nested.extend(std::iter::repeat_n(b"[1,".as_slice(), 15).flatten());
    nested.push(b'1');
    nested.extend(std::iter::repeat_n(b']', 15));
    nested.push(b'}');
    assert!(decode_host(&nested).is_ok());
    let mut string = b"{\"type\":\"click\",\"key\":\"".to_vec();
    string.resize(max - 2, b'k');
    string.extend_from_slice(b"\"}");
    assert_eq!(string.len(), max);
    assert!(
        matches!(decode_program(&string), Ok(crate::protocol::ProgramMessage::Click { key }) if key.len() == max - 25)
    );
}
