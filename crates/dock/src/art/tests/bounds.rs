//! The bounds on icon files, each checked for its own reason: a file that
//! would draw were it not for the bound is refused, and one just inside it
//! is drawn.
use std::io::{Read, Write};
use std::sync::mpsc;
use std::time::Duration;

use flate2::Compression;
use flate2::write::GzEncoder;

use super::*;
use crate::art::raster::{MAX_FILE, at_most, inflated};

/// An SVG that fills its 10 x 10 with black.
const FILLED: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#;

/// `FILLED` with `pad` spaces inside it, gzipped: a few KiB that inflate
/// to `pad` bytes and more. Written in pieces, so nothing that size is held.
fn svgz(pad: u64) -> Vec<u8> {
    let (head, tail) = FILLED.split_at(FILLED.len() - "</svg>".len());
    let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
    gz.write_all(head.as_bytes()).unwrap();
    let spaces = vec![b' '; 1 << 20];
    let mut left = pad;
    while left > 0 {
        let n = left.min(spaces.len() as u64) as usize;
        gz.write_all(&spaces[..n]).unwrap();
        left -= n as u64;
    }
    gz.write_all(tail.as_bytes()).unwrap();
    gz.finish().unwrap()
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
    gz.write_all(bytes).unwrap();
    gz.finish().unwrap()
}

fn png(img: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(img.clone())
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

/// A reader of `left` bytes that counts how many were taken from it.
struct Counted {
    left: u64,
    taken: u64,
}

impl Read for Counted {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = (buf.len() as u64).min(self.left) as usize;
        buf[..n].fill(b' ');
        self.left -= n as u64;
        self.taken += n as u64;
        Ok(n)
    }
}

#[test]
fn a_bounded_read_takes_no_more_than_one_byte_past_its_bound() {
    let mut big = Counted {
        left: 64 << 20,
        taken: 0,
    };
    assert_eq!(at_most(&mut big, 1024).unwrap(), None);
    assert_eq!(big.taken, 1025, "read past the bound");
    for (len, kept) in [(1024, true), (1025, false), (0, true)] {
        let mut r = Counted {
            left: len,
            taken: 0,
        };
        let got = at_most(&mut r, 1024).unwrap();
        assert_eq!(got.map(|b| b.len() as u64), kept.then_some(len), "{len}");
    }
    let mut none = Counted { left: 5, taken: 0 };
    assert_eq!(at_most(&mut none, 0).unwrap(), None);
    assert_eq!(none.taken, 1);
    let mut all = Counted { left: 5, taken: 0 };
    assert!(
        at_most(&mut all, u64::MAX).unwrap().is_some(),
        "no overflow"
    );
}

#[test]
fn a_compressed_svg_inflates_to_its_bound_and_no_further() {
    // 1 MiB of SVG in a few KiB: past a bound of 1 KiB, wherever it is.
    let bomb = svgz(1 << 20);
    let err = inflated(&bomb, 1024).unwrap_err();
    assert_eq!(err, "inflates to more than 1024 bytes");
    let exact = svgz(1024 - FILLED.len() as u64);
    assert_eq!(inflated(&exact, 1024).unwrap().len(), 1024);
    assert!(inflated(&exact, 1023).is_err(), "one byte short");
    // Not gzip: as it was, at any bound.
    assert_eq!(&*inflated(FILLED.as_bytes(), 0).unwrap(), FILLED.as_bytes());
    let broken = inflated(&bomb[..20], 1024).unwrap_err();
    assert!(broken.starts_with("broken gzip"), "{broken}");
}

#[test]
fn a_compressed_svg_draws_until_it_inflates_past_the_file_bound() {
    let s = Scratch::new("svgz");
    let small = s.file("small.svgz", &svgz(0));
    let icon = load(&small, 20, false).expect("a small .svgz draws");
    assert_eq!(alpha_at(&icon.image, 10, 10), 255);
    // Just inside the bound, it still draws.
    let inside = MAX_FILE - FILLED.len() as u64;
    let at = s.file("at.svgz", &svgz(inside));
    assert!(load(&at, 20, false).is_some(), "inflates to MAX_FILE");
    // One byte more is refused, though the SVG is good and the file small.
    let bomb = svgz(inside + 1);
    assert!((bomb.len() as u64) < MAX_FILE / 100, "{} bytes", bomb.len());
    let past = s.file("past.svgz", &bomb);
    assert!(load(&past, 20, false).is_none(), "inflates past MAX_FILE");
    // So is a gzip inside the gzip (usvg would inflate it again), and a
    // broken one.
    let twice = s.file("twice.svgz", &gzip(&svgz(0)));
    assert!(load(&twice, 20, false).is_none());
    let broken = s.file("broken.svgz", &svgz(0)[..20]);
    assert!(load(&broken, 20, false).is_none());
}

#[test]
fn an_svg_draws_a_plain_svg_inside_it_but_no_compressed_one() {
    let s = Scratch::new("svgz-inside");
    let embed = |data: &[u8]| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10" height="10"><image width="10" height="10" xlink:href="data:image/svg+xml;base64,{}"/></svg>"#,
            base64(data)
        )
    };
    let plain = s.file("plain.svg", embed(FILLED.as_bytes()).as_bytes());
    let icon = load(&plain, 20, false).unwrap();
    assert_eq!(alpha_at(&icon.image, 10, 10), 255, "a plain SVG inside");
    let zipped = s.file("zipped.svg", embed(&svgz(0)).as_bytes());
    let icon = load(&zipped, 20, false).unwrap();
    assert_eq!(alpha_at(&icon.image, 10, 10), 0, "a compressed SVG inside");
}

#[test]
fn a_file_past_the_bound_is_refused_though_it_would_draw() {
    let s = Scratch::new("big");
    // A good PNG, then zeros, which the decoder never reads: only the
    // bound refuses it.
    let good = png(&square(8, 0, 8));
    let padded = |name: &str, len: u64| {
        let path = s.file(name, &good);
        std::fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(len)
            .unwrap();
        path
    };
    let at = padded("at.png", MAX_FILE);
    let icon = load(&at, 8, false).expect("a file of MAX_FILE bytes draws");
    assert_eq!(alpha_at(&icon.image, 4, 4), 255);
    let past = padded("past.png", MAX_FILE + 1);
    assert!(load(&past, 8, false).is_none(), "one byte more is refused");
}

#[test]
fn a_fifo_is_refused_without_being_opened() {
    let s = Scratch::new("fifo");
    let fifo = s.0.join("icon.png");
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap();
    assert!(made.success());
    let path = fifo.display().to_string();
    // Opening it would wait for a writer: give it a deadline, so that a
    // regression fails here rather than hangs the suite.
    let (tx, rx) = mpsc::channel();
    let looking = path.clone();
    std::thread::spawn(move || {
        let _ = tx.send(load(&looking, 8, false).is_none());
    });
    let refused = rx.recv_timeout(Duration::from_secs(5));
    if refused.is_err() {
        // Let the stuck open(2) go: a writer that closes at once.
        let _ = std::fs::OpenOptions::new().write(true).open(&fifo);
    }
    assert_eq!(refused, Ok(true), "a FIFO must be refused, not opened");
}

/// An SVG of side 8 with an opaque PNG `w` x `h` inside, stretched over
/// all of it, so that any of the picture drawn shows.
fn embedding(w: u32, h: u32) -> String {
    let img = RgbaImage::from_pixel(w, h, Rgba([9, 9, 9, 255]));
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="8" height="8"><image width="8" height="8" preserveAspectRatio="none" xlink:href="data:image/png;base64,{}"/></svg>"#,
        base64(&png(&img))
    )
}

#[test]
fn an_embedded_picture_draws_up_to_the_side_bound_and_not_past_it() {
    let s = Scratch::new("embedded");
    for (name, w, h, drawn) in [
        ("small.svg", 8, 8, true),
        ("at-wide.svg", 8192, 1, true),
        ("at-tall.svg", 1, 8192, true),
        ("past-wide.svg", 8193, 1, false),
        ("past-tall.svg", 1, 8193, false),
    ] {
        let icon = load(&s.file(name, embedding(w, h).as_bytes()), 16, false).unwrap();
        let alpha = alpha_at(&icon.image, 8, 8);
        assert_eq!(alpha == 255, drawn, "{name}: alpha {alpha}");
    }
}
