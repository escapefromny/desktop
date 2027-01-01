//! Pictures from good, broken, huge and hostile files, and text from any
//! name.
use std::path::PathBuf;

use image::{Rgba, RgbaImage};

use super::cache::Cache;
use super::face::stack_face;
use super::icons::{self, Icon, load};
use super::page::{control_text, prepare};
use super::text::{self, line, line_in, shorten, xml_text};
use super::turn::turned;
use super::{bytes, picture};
use crate::protocol::{Display, Does, Face, Item, Layer, Page, PageKind, View};

/// A directory of its own under the system's temporary one, removed when
/// dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("efny-dock-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> String {
        let p = self.0.join(name);
        std::fs::write(&p, bytes).unwrap();
        p.display().to_string()
    }

    fn png(&self, name: &str, img: &RgbaImage) -> String {
        let p = self.0.join(name);
        img.save(&p).unwrap();
        p.display().to_string()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn alpha_at(p: &super::Picture, x: u32, y: u32) -> u8 {
    let (side, b) = bytes(p).unwrap();
    b[((y * side + x) * 4 + 3) as usize]
}

/// Opaque in [lo, hi) on both axes.
fn square(side: u32, lo: u32, hi: u32) -> RgbaImage {
    RgbaImage::from_fn(side, side, |x, y| {
        let inside = (lo..hi).contains(&x) && (lo..hi).contains(&y);
        Rgba([200, 10, 10, if inside { 255 } else { 0 }])
    })
}

#[test]
fn icons_that_cannot_be_drawn_are_none() {
    let s = Scratch::new("broken");
    let big = s.0.join("big.png");
    std::fs::File::create(&big)
        .unwrap()
        .set_len(33 * 1024 * 1024)
        .unwrap();
    for path in [
        String::new(),
        "relative/icon.png".into(),
        s.0.join("missing.png").display().to_string(),
        s.0.display().to_string(),
        "/dev/zero".into(),
        s.file("broken.png", b"\x89PNG\r\n\x1a\nnot really"),
        s.file("broken.svg", b"<svg xmlns='http://www.w3.org/2000/svg'><g>"),
        s.file("empty.svg", b""),
        big.display().to_string(),
        s.png("wide.png", &RgbaImage::new(9000, 1)),
    ] {
        assert!(load(&path, 48, true).is_none(), "{path}");
    }
}

#[test]
fn a_png_is_drawn_centred_and_never_stretched() {
    let s = Scratch::new("png");
    let wide = s.png(
        "wide.png",
        &RgbaImage::from_pixel(40, 20, Rgba([1, 2, 3, 255])),
    );
    let icon = load(&wide, 48, false).unwrap();
    assert_eq!(bytes(&icon.image).unwrap().0, 48);
    assert_eq!(
        (alpha_at(&icon.image, 24, 2), alpha_at(&icon.image, 24, 24)),
        (0, 255)
    );
}

#[test]
fn normalizing_grows_an_icon_with_margins_and_draws_it_larger() {
    let s = Scratch::new("fit");
    let small = s.png("small.png", &square(100, 30, 70));
    let icon = load(&small, 50, true).unwrap();
    assert!((icon.fit.scale - 1.2).abs() < 1e-9, "{:?}", icon.fit);
    assert_eq!(bytes(&icon.image).unwrap().0, 60);
    let plain = load(&small, 50, false).unwrap();
    assert_eq!((plain.fit.scale, bytes(&plain.image).unwrap().0), (1.0, 50));
}

#[test]
fn a_symbolic_icon_is_white_or_black_on_a_light_ground() {
    let s = Scratch::new("shape");
    let path = s.png("a-symbolic.png", &square(16, 0, 16));
    let icon = load(&path, 16, false).unwrap();
    let (_, b) = bytes(&icon.image).unwrap();
    assert_eq!(&b[..4], &[255, 255, 255, 255]);
    let on = |icon: &Icon, light| bytes(&icon.on(light)).unwrap().1[..4].to_vec();
    assert_eq!(
        (on(&icon, false), on(&icon, true)),
        (vec![255; 4], vec![0, 0, 0, 255])
    );
    assert_eq!(icon.bytes(), 2 * 16 * 16 * 4);
    let own = load(&s.png("a.png", &square(16, 0, 16)), 16, false).unwrap();
    assert_eq!(
        on(&own, false),
        on(&own, true),
        "any other has its own colours"
    );
}

#[test]
fn an_svg_draws_but_reads_no_other_file_and_no_huge_picture() {
    let s = Scratch::new("svg");
    let png = s.png("inside.png", &square(8, 0, 8));
    let plain = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#;
    let icon = load(&s.file("plain.svg", plain.as_bytes()), 20, false).unwrap();
    assert_eq!(alpha_at(&icon.image, 10, 10), 255);
    let linked = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="8" height="8"><image width="8" height="8" xlink:href="{png}"/></svg>"#
    );
    let icon = load(&s.file("linked.svg", linked.as_bytes()), 16, false).unwrap();
    assert_eq!(alpha_at(&icon.image, 8, 8), 0, "a linked file is not read");
    let mut wide = Vec::new();
    let img = image::DynamicImage::ImageRgba8(RgbaImage::new(9000, 1));
    img.write_to(
        &mut std::io::Cursor::new(&mut wide),
        image::ImageFormat::Png,
    )
    .unwrap();
    let mut small = Vec::new();
    let img = image::DynamicImage::ImageRgba8(square(8, 0, 8));
    img.write_to(
        &mut std::io::Cursor::new(&mut small),
        image::ImageFormat::Png,
    )
    .unwrap();
    let embed = |data: &[u8]| {
        let b64 = base64(data);
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="8" height="8"><image width="8" height="8" xlink:href="data:image/png;base64,{b64}"/></svg>"#
        )
    };
    let icon = load(&s.file("small.svg", embed(&small).as_bytes()), 16, false).unwrap();
    assert_eq!(
        alpha_at(&icon.image, 8, 8),
        255,
        "an embedded icon-sized picture is drawn"
    );
    let icon = load(&s.file("huge.svg", embed(&wide).as_bytes()), 16, false).unwrap();
    assert_eq!(
        alpha_at(&icon.image, 8, 0),
        0,
        "a huge embedded picture is not"
    );
}

fn base64(data: &[u8]) -> String {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            let c = if i <= chunk.len() {
                ABC[((n >> (18 - 6 * i)) & 63) as usize]
            } else {
                b'='
            };
            out.push(c as char);
        }
    }
    out
}

mod bounds;
mod faces;
mod fonts;
mod held;
mod logged;
mod names;
mod piles;
mod sfnt;
mod warm;
