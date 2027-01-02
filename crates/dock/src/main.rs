//! `efny-dock`: EscapeFromNY's dock, run by the GNOME Shell extension with
//! the protocol on its stdin and stdout (`PROTOCOL.md`). stdout carries
//! only protocol lines (and `--version`'s one line); anything said to a
//! person goes to stderr.
use std::io::{self, BufReader, Write};
use std::process::ExitCode;
use std::time::Instant;

use efny_dock::art::warm::Found;
use efny_dock::cli::{self, Command};
use efny_dock::exit::{FAILURE, NO_DISPLAY, OK, PROTOCOL, USAGE};
use efny_dock::link::{self, Outbox, Start};
use efny_dock::log::Step;
use efny_dock::protocol::{LineReader, OUTBOX_LEN};
use efny_dock::{art, log, ui};

fn main() -> ExitCode {
    efnyui::theme::answer();
    match cli::parse(std::env::args_os().skip(1)) {
        Ok(Command::Run) => {
            // Before the clock, the hello and any thread.
            efnyui::thrift::start(|m| log::line(m));
            ExitCode::from(run(Instant::now()))
        }
        Ok(Command::Version) => {
            let mut out = io::stdout();
            match writeln!(out, "{}", cli::version()).and_then(|()| out.flush()) {
                Ok(()) => ExitCode::from(OK),
                Err(_) => ExitCode::from(FAILURE),
            }
        }
        Err(e) => {
            log::line(e);
            ExitCode::from(USAGE)
        }
    }
}

/// Whether there is a Wayland display to connect to.
fn display() -> bool {
    let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    set("WAYLAND_DISPLAY") || set("WAYLAND_SOCKET")
}

/// The fonts are found (on their own thread, beside gpui's start).
fn found(found: Found) {
    log::step(Step::Font);
    let ms = found.took.as_secs_f64() * 1000.0;
    log::debug(format_args!(
        "the labels' font is {}, looked up in {ms:.0} ms",
        log::shown(&found.family)
    ));
}

fn run(epoch: Instant) -> u8 {
    log::set_debug(cli::debug(std::env::var_os("EFNY_DOCK_DEBUG")));
    log::set_epoch(epoch);
    let mut stdout = io::stdout();
    if let Err(e) = link::write_hello(&mut stdout) {
        log::line(format_args!("could not write to stdout: {e}"));
        return FAILURE;
    }
    log::step(Step::Hello);
    let mut lines = LineReader::new(BufReader::new(io::stdin()));
    match link::handshake(&mut lines) {
        Start::Go => log::step(Step::Handshake),
        Start::End(why) => {
            log::debug(why);
            return OK;
        }
        Start::Failed(why) => {
            log::line(why);
            return FAILURE;
        }
        Start::Mismatch(why) => {
            log::line(why);
            return PROTOCOL;
        }
    }
    if !display() {
        log::line("no Wayland display: WAYLAND_DISPLAY is not set");
        return NO_DISPLAY;
    }
    art::fonts::follow_desktop_font();
    if let Err(e) = art::warm::fonts(found) {
        // Each label looks them up as it needs them instead.
        log::line(format_args!("could not start looking up the fonts: {e}"));
    }
    let (outbox, _writer) = Outbox::start(stdout, OUTBOX_LEN);
    let (inbox, events) = link::inbox();
    if let Err(e) = link::spawn(lines, inbox) {
        log::line(format_args!("could not start reading stdin: {e}"));
        return FAILURE;
    }
    ui::run(events, outbox, epoch)
}
