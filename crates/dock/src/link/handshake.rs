//! The handshake (`PROTOCOL.md`, "Handshake"): the program writes its
//! `hello` before anything slow and reads the host's as its first line,
//! before opening any window.
use std::io::{self, BufRead, Write};

use crate::protocol::{Hello, LineReader, Next, ProgramMessage, VERSION, first_line_from_host};

/// What the host's first line means.
#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    /// A `hello` of this version: carry on.
    Go,
    /// stdin ended before a whole line: there is no host.
    End(String),
    /// stdin could not be read: say why and exit as a failure.
    Failed(String),
    /// Anything else: say what it was and exit with `EXIT_PROTOCOL`.
    Mismatch(String),
}

/// Writes the program's `hello`, straight away and in full.
pub fn write_hello(out: &mut impl Write) -> io::Result<()> {
    let line = ProgramMessage::Hello { version: VERSION }
        .encode()
        .map_err(|e| io::Error::other(e.to_string()))?;
    out.write_all(line.as_bytes())?;
    out.write_all(b"\n")?;
    out.flush()
}

/// Reads and checks the host's first line.
pub fn handshake<R: BufRead>(lines: &mut LineReader<R>) -> Start {
    match lines.next_line() {
        Ok(Next::Line(line)) => match first_line_from_host(line) {
            Hello::Matches => Start::Go,
            Hello::Mismatch { version } => Start::Mismatch(format!(
                "the host speaks protocol version {version}, this program {VERSION}"
            )),
            Hello::NotHello(what) => Start::Mismatch(what),
        },
        Ok(Next::TooLong) => Start::Mismatch("the first line was rejected: too-long".into()),
        Ok(Next::End) => Start::End("stdin ended before the host's hello".into()),
        Err(e) => Start::Failed(format!("could not read stdin: {e}")),
    }
}
