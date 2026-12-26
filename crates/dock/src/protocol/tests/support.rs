//! Reading `protocol-fixtures.jsonl`, and comparing JSON as JSON.
use serde_json::Value;

use crate::protocol::{DecodeError, decode_host, decode_program};

pub const FIXTURES: &str = include_str!("../../../protocol-fixtures.jsonl");
pub const PROTOCOL_MD: &str = include_str!("../../../PROTOCOL.md");

/// One case of the fixture file.
#[derive(Debug)]
pub struct Case {
    pub number: usize,
    pub from: String,
    pub expect: String,
    pub bytes: Vec<u8>,
    pub canonical: Option<String>,
    pub at: Option<String>,
}

pub fn records() -> Vec<Value> {
    FIXTURES
        .lines()
        .map(|l| serde_json::from_str(l).expect("a fixture record is JSON"))
        .collect()
}

pub fn header() -> Value {
    records()
        .into_iter()
        .find_map(|r| r.get("header").cloned())
        .expect("the fixtures have a header")
}

/// The line as the fixture builds it: `line` or `bytes`, padded with spaces
/// before its last byte to `padTo` bytes.
fn bytes_of(r: &Value) -> Vec<u8> {
    let mut bytes = match (&r["line"], &r["bytes"]) {
        (Value::String(s), Value::Null) => s.as_bytes().to_vec(),
        (Value::Null, Value::Array(b)) => b
            .iter()
            .map(|b| u8::try_from(b.as_u64().unwrap()).unwrap())
            .collect(),
        _ => panic!("a case has line or bytes: {r}"),
    };
    if let Some(n) = r["padTo"].as_u64() {
        let n = usize::try_from(n).unwrap();
        assert!(
            bytes.len() < n && !bytes.is_empty(),
            "padTo grows the line: {r}"
        );
        let last = bytes.pop().unwrap();
        bytes.resize(n - 1, b' ');
        bytes.push(last);
    }
    bytes
}

pub fn cases() -> Vec<Case> {
    let records = records();
    let cases: Vec<Case> = records
        .iter()
        .enumerate()
        .filter(|(_, r)| r.get("header").is_none())
        .map(|(i, r)| Case {
            number: i + 1,
            from: r["from"].as_str().expect("from").to_string(),
            expect: r["expect"].as_str().expect("expect").to_string(),
            bytes: bytes_of(r),
            canonical: r["canonical"].as_str().map(str::to_string),
            at: r["at"].as_str().map(str::to_string),
        })
        .collect();
    assert!(cases.len() > 100, "the fixtures were all read");
    cases
}

/// Decodes `bytes` as sent by `from` and encodes the message again,
/// checking that the new line decodes to the same message.
pub fn reencode(from: &str, bytes: &[u8]) -> Result<String, DecodeError> {
    match from {
        "host" => {
            let m = decode_host(bytes)?;
            let line = m.encode().expect("a decoded message encodes");
            assert_eq!(decode_host(line.as_bytes()).as_ref(), Ok(&m), "{line}");
            Ok(line)
        }
        "program" => {
            let m = decode_program(bytes)?;
            let line = m.encode().expect("a decoded message encodes");
            assert_eq!(decode_program(line.as_bytes()).as_ref(), Ok(&m), "{line}");
            Ok(line)
        }
        other => panic!("from is host or program, not {other}"),
    }
}

/// The same JSON: numbers by value (1 and 1.0 are one number, as in
/// JavaScript), objects whatever their key order.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}
