//! The pipes: the handshake, the reader's order and bound, rejections that
//! never end it, the outbox that drops instead of blocking, the page thread.
use std::io::{self, BufRead, Cursor, Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::{Event, Outbox, Rejections, Start, handshake, inbox, spawn, write_hello};
use crate::protocol::{
    DecodeError, HostMessage, INBOX_LEN, LineReader, OUTBOX_LEN, ProgramMessage, Reject, VERSION,
    decode_host,
};

const DEADLINE: Duration = Duration::from_secs(10);

fn first(text: &str) -> Start {
    handshake(&mut LineReader::new(Cursor::new(text.as_bytes().to_vec())))
}

#[test]
fn the_handshake_takes_only_a_hello_of_this_version() {
    let ok_hello = format!("{{\"type\":\"hello\",\"version\":{VERSION}}}\n");
    assert_eq!(first(&ok_hello), Start::Go);
    let ok_crlf = format!("{{\"version\":{VERSION},\"type\":\"hello\",\"x\":[]}}\r\n");
    assert_eq!(first(&ok_crlf), Start::Go);
    let other = VERSION + 1;
    let bad_hello = format!("{{\"type\":\"hello\",\"version\":{other}}}\n");
    let Start::Mismatch(why) = first(&bad_hello) else {
        panic!()
    };
    assert!(
        why.contains(&format!("version {other}")) && why.contains(&format!("program {VERSION}")),
        "{why}"
    );
    let Start::Mismatch(why) = first("{\"type\":\"ping\",\"id\":1}\n") else {
        panic!()
    };
    assert!(why.contains("ping"), "{why}");
    assert!(matches!(first("garbage\n"), Start::Mismatch(_)));
    assert!(matches!(first("\n"), Start::Mismatch(_)));
    let long = format!("{}\n", "x".repeat(100));
    let start = handshake(&mut LineReader::with_max(
        Cursor::new(long.into_bytes()),
        10,
    ));
    assert!(
        matches!(start, Start::Mismatch(ref w) if w.contains("too-long")),
        "{start:?}"
    );
    assert!(matches!(first(""), Start::End(_)));
    let no_nl = format!("{{\"type\":\"hello\",\"version\":{VERSION}}}");
    assert!(
        matches!(first(&no_nl), Start::End(_)),
        "no newline: incomplete"
    );
}

#[test]
fn the_programs_hello_is_one_whole_line() {
    let mut out = Vec::new();
    write_hello(&mut out).unwrap();
    let (line, end) = out.split_at(out.len() - 1);
    assert_eq!(end, b"\n");
    assert!(!line.contains(&b'\n'));
    let hello = crate::protocol::decode_program(line).unwrap();
    assert_eq!(hello, ProgramMessage::Hello { version: VERSION });
}

/// A stdin that counts the bytes taken from it.
struct Counted {
    inner: Cursor<Vec<u8>>,
    taken: Arc<AtomicUsize>,
}

impl Read for Counted {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }
}

impl BufRead for Counted {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.inner.fill_buf()
    }
    fn consume(&mut self, n: usize) {
        self.taken.fetch_add(n, Ordering::SeqCst);
        self.inner.consume(n);
    }
}

fn wait_until(what: &str, mut ok: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ok() {
        assert!(start.elapsed() < DEADLINE, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Runs `f` on a thread of its own and fails if it is not done by the
/// deadline: a regression that blocks fails the test, not hangs the suite.
fn within<T: Send + 'static>(what: &str, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)));
    });
    match rx.recv_timeout(DEADLINE) {
        Ok(Ok(v)) => v,
        Ok(Err(panic)) => std::panic::resume_unwind(panic),
        Err(_) => panic!("{what}: still blocked after {DEADLINE:?}"),
    }
}

fn next(rx: &async_channel::Receiver<Event>) -> Event {
    let start = Instant::now();
    loop {
        if let Ok(e) = rx.try_recv() {
            return e;
        }
        assert!(start.elapsed() < DEADLINE, "no event came");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn read_all(text: &str) -> Vec<Event> {
    read_until(text, |_| true)
}

/// Every event until stdin's end and then until `done` holds of them all:
/// pages may come after the end.
fn read_until(text: &str, done: impl Fn(&[Event]) -> bool) -> Vec<Event> {
    let (tx, rx) = inbox();
    let taken = Arc::default();
    let stdin = Counted {
        inner: Cursor::new(text.as_bytes().to_vec()),
        taken,
    };
    spawn(LineReader::new(stdin), tx).unwrap();
    let mut events = vec![];
    loop {
        let e = next(&rx);
        events.push(e);
        if events.iter().any(|e| matches!(e, Event::End)) && done(&events) {
            return events;
        }
    }
}

#[test]
fn the_reader_keeps_order_drops_what_it_rejects_and_ends_at_eof() {
    let text = concat!(
        "{\"type\":\"tiles\",\"tiles\":[{\"kind\":\"separator\",\"key\":\"s\"}]}\n",
        "garbage\n",
        "{\"type\":\"nope\"}\n",
        "{\"type\":\"hello\",\"version\":1}\n",
        "{\"type\":\"ping\",\"id\":1}\n",
        "[1,2]\n",
        "{\"type\":\"gap\",\"place\":-1}\n",
        "{\"type\":\"close\"}\n",
        "{\"type\":\"ping\",\"id\":2}",
    );
    let events = read_all(text);
    let names: Vec<String> = events
        .iter()
        .map(|e| match e {
            Event::Host(m) => m.name().to_string(),
            Event::Tiles(t) => format!("tiles {}", t.len()),
            Event::Stack(_) => "stack".into(),
            Event::Subfolder(_) => "subfolder".into(),
            Event::End => "end".into(),
            Event::Failed => "failed".into(),
        })
        .collect();
    // The last ping has no newline: incomplete, dropped.
    assert_eq!(names, ["tiles 1", "ping", "close", "end"]);
}

/// A stdout that takes nothing until it is let go.
struct Gate {
    started: mpsc::Sender<()>,
    go: Arc<Mutex<mpsc::Receiver<()>>>,
    out: Arc<Mutex<Vec<u8>>>,
}

impl Write for Gate {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = self.started.send(());
        let _ = self.go.lock().unwrap().recv();
        self.out.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Broken;

impl Write for Broken {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

mod logged;
mod pages;
mod queues;
mod reader;
