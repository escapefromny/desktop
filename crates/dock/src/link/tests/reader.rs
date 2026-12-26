//! How the reader ends: at stdin's end, at an error reading it (a failure,
//! not an end), and not at a line too long, which it drops and reads on.
use super::*;

/// A stdin that gives `text`, then fails every read. After `errors` failed
/// reads it ends instead, so that a reader that would retry for ever ends
/// the test rather than spins in it.
struct Failing {
    text: Cursor<Vec<u8>>,
    errors: usize,
}

impl Failing {
    fn new(text: &str, errors: usize) -> Failing {
        Failing {
            text: Cursor::new(text.as_bytes().to_vec()),
            errors,
        }
    }
}

impl Read for Failing {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let chunk = self.fill_buf()?;
        let n = chunk.len().min(buf.len());
        buf[..n].copy_from_slice(&chunk[..n]);
        self.consume(n);
        Ok(n)
    }
}

impl BufRead for Failing {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.text.position() < self.text.get_ref().len() as u64 {
            return self.text.fill_buf();
        }
        if self.errors == 0 {
            return Ok(&[]);
        }
        self.errors -= 1;
        Err(io::Error::from_raw_os_error(21))
    }
    fn consume(&mut self, n: usize) {
        self.text.consume(n);
    }
}

/// Every event until the inbox closes (both threads gone), with a deadline.
fn events_of(lines: LineReader<impl BufRead + Send + 'static>) -> Vec<String> {
    let (tx, rx) = inbox();
    spawn(lines, tx).unwrap();
    let start = Instant::now();
    let mut names = vec![];
    loop {
        match rx.try_recv() {
            Ok(e) => names.push(match e {
                Event::Host(m) => m.name().to_string(),
                Event::End => "end".into(),
                Event::Failed => "failed".into(),
                other => format!("{other:?}"),
            }),
            Err(async_channel::TryRecvError::Closed) => return names,
            Err(async_channel::TryRecvError::Empty) => {
                assert!(start.elapsed() < DEADLINE, "no end came: {names:?}");
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

#[test]
fn an_error_reading_stdin_is_a_failure_not_an_end() {
    let ping = "{\"type\":\"ping\",\"id\":1}\n";
    let events = events_of(LineReader::new(Failing::new(ping, 1000)));
    assert_eq!(events, ["ping", "failed"], "once, then nothing more");
    // Before a line is whole, too.
    let events = events_of(LineReader::new(Failing::new("{\"type\":\"pi", 1000)));
    assert_eq!(events, ["failed"]);
}

#[test]
fn the_handshake_tells_a_read_error_from_an_end() {
    let start = handshake(&mut LineReader::new(Failing::new("", 1)));
    let Start::Failed(why) = start else {
        panic!("{start:?}")
    };
    assert!(why.contains("could not read stdin"), "{why}");
    assert!(why.contains("directory"), "says what failed: {why}");
    let start = handshake(&mut LineReader::new(Failing::new("", 0)));
    assert!(matches!(start, Start::End(_)), "{start:?}");
}

#[test]
fn a_line_too_long_is_dropped_and_the_reader_reads_on() {
    let ping = |id| format!("{{\"type\":\"ping\",\"id\":{id}}}\n");
    let text = [ping(1), format!("{}\n", "x".repeat(200)), ping(2)].concat();
    let lines = LineReader::with_max(Cursor::new(text.into_bytes()), 64);
    assert_eq!(events_of(lines), ["ping", "ping", "end"]);
}
