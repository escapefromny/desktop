//! The line reader and the depth count.
use std::collections::VecDeque;
use std::io::{self, BufReader, Cursor, Read};

use crate::protocol::{LineReader, MAX_LINE_BYTES, Next, depth};

/// Gives its chunks one read at a time; `None` is an error of that kind.
struct Chunks(VecDeque<Result<Vec<u8>, io::ErrorKind>>);

impl Read for Chunks {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        match self.0.pop_front() {
            None => Ok(0),
            Some(Err(kind)) => Err(kind.into()),
            Some(Ok(mut chunk)) => {
                let n = chunk.len().min(out.len());
                out[..n].copy_from_slice(&chunk[..n]);
                if n < chunk.len() {
                    self.0.push_front(Ok(chunk.split_off(n)));
                }
                Ok(n)
            }
        }
    }
}

#[derive(Debug, PartialEq)]
enum Got {
    Line(String),
    TooLong,
    Failed(io::ErrorKind),
}

/// Everything `reader` gives up to its end.
fn all<R: io::BufRead>(mut reader: LineReader<R>) -> Vec<Got> {
    let mut out = vec![];
    loop {
        match reader.next_line() {
            Ok(Next::Line(l)) => out.push(Got::Line(String::from_utf8(l.to_vec()).unwrap())),
            Ok(Next::TooLong) => out.push(Got::TooLong),
            Ok(Next::End) => return out,
            Err(e) => out.push(Got::Failed(e.kind())),
        }
    }
}

fn line(s: &str) -> Got {
    Got::Line(s.into())
}

fn chunked(parts: &[&str], max: usize) -> Vec<Got> {
    let chunks = parts.iter().map(|p| Ok(p.as_bytes().to_vec())).collect();
    // A 4-byte buffer, so lines cross many reads.
    all(LineReader::with_max(
        BufReader::with_capacity(4, Chunks(chunks)),
        max,
    ))
}

#[test]
fn splits_lines_and_drops_an_unfinished_last_one() {
    let got = all(LineReader::new(Cursor::new(b"a\n\nbc\r\nlast".to_vec())));
    assert_eq!(got, [line("a"), line(""), line("bc\r")]);
}

#[test]
fn lines_may_cross_reads_and_buffers() {
    let got = chunked(&["{\"ty", "pe\":", "\"close\"}\n{", "}\n"], 100);
    assert_eq!(got, [line("{\"type\":\"close\"}"), line("{}")]);
}

#[test]
fn a_line_at_the_cap_is_kept_and_one_over_is_skipped_whole() {
    let got = chunked(&["12345\n", "123456\n", "1234567890", "12345\nok\n"], 5);
    assert_eq!(got, [line("12345"), Got::TooLong, Got::TooLong, line("ok")]);
}

#[test]
fn a_skipped_line_is_not_held() {
    // Far more than the cap, in pieces: the reader must not keep it.
    let mut parts = vec!["x"; 10_000];
    parts.push("\nafter\n");
    let chunks = parts.iter().map(|p| Ok(p.as_bytes().to_vec())).collect();
    let mut reader = LineReader::with_max(BufReader::with_capacity(4, Chunks(chunks)), 8);
    assert_eq!(reader.next_line().unwrap(), Next::TooLong);
    assert!(reader.held() <= 8, "held {}", reader.held());
    assert_eq!(reader.next_line().unwrap(), Next::Line(b"after"));
}

#[test]
fn a_long_line_at_the_end_without_newline_is_just_the_end() {
    assert_eq!(chunked(&["ok\n", "1234567890"], 5), [line("ok")]);
}

#[test]
fn interrupted_reads_are_retried_and_other_errors_resume() {
    let chunks = VecDeque::from([
        Ok(b"ab".to_vec()),
        Err(io::ErrorKind::Interrupted),
        Ok(b"c".to_vec()),
        Err(io::ErrorKind::WouldBlock),
        Ok(b"d\ne\n".to_vec()),
    ]);
    let got = all(LineReader::with_max(
        BufReader::with_capacity(2, Chunks(chunks)),
        10,
    ));
    assert_eq!(
        got,
        [
            Got::Failed(io::ErrorKind::WouldBlock),
            line("abcd"),
            line("e")
        ]
    );
}

#[test]
fn the_default_cap_is_the_protocols() {
    let mut big = vec![b'x'; MAX_LINE_BYTES];
    big.push(b'\n');
    big.extend_from_slice(&[b'y'; MAX_LINE_BYTES + 1]);
    big.extend_from_slice(b"\nz\n");
    let got = all(LineReader::new(Cursor::new(big)));
    assert_eq!(got.len(), 3);
    assert!(matches!(&got[0], Got::Line(l) if l.len() == MAX_LINE_BYTES));
    assert_eq!(got[1..], [Got::TooLong, line("z")]);
}

#[test]
fn depth_counts_nesting_outside_strings() {
    let cases: [(&str, usize); 12] = [
        ("", 0),
        ("1", 0),
        ("{}", 1),
        ("[[]]", 2),
        ("[[],[[]]]", 3),
        (r#"{"a":"[[[["}"#, 1),
        (r#"{"a":"\"[[["}"#, 1),
        (r#"{"a":"\\"}[[["#, 3),
        ("]]]]{", 1),
        ("[[[[[", 5),
        (r#""unterminated [[["#, 0),
        (r#"{"a":"\\\"[["}"#, 1),
    ];
    for (text, want) in cases {
        assert_eq!(depth(text.as_bytes()), want, "{text}");
    }
}
