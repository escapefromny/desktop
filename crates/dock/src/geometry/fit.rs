//! Icon normalization, ported from the extension's `icon-fit.ts`: icons
//! that fill their square and icons with margins built in are drawn at the
//! same visible size, their bottoms in line.
use image::RgbaImage;

/// `ICON_FIT_TARGET`.
const TARGET: f64 = 0.84;
/// `ICON_FIT_CAP`.
const CAP: f64 = 0.2;
/// `ICON_FIT_ALPHA`.
const ALPHA: u8 = 64;

/// The icon's scale, and its visible part as fractions of its square.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub scale: f64,
    /// The bottom of the visible part.
    pub bottom: f64,
    /// The visible part's centre, 0 to 1.
    pub centre: (f64, f64),
}

impl Fit {
    /// Not normalized: drawn as it comes.
    pub const NONE: Fit = Fit {
        scale: 1.0,
        bottom: 1.0 - (1.0 - TARGET) / 2.0,
        centre: (0.5, 0.5),
    };

    /// For a visible box, as fractions of the icon's square (`iconFit`).
    pub fn of(x0: f64, y0: f64, x1: f64, y1: f64) -> Fit {
        let extent = (x1 - x0).max(y1 - y0);
        if extent.is_nan() || extent <= 0.0 {
            return Fit::NONE;
        }
        Fit {
            scale: (TARGET / extent).clamp(1.0 - CAP, 1.0 + CAP),
            bottom: y1,
            centre: ((x0 + x1) / 2.0, (y0 + y1) / 2.0),
        }
    }

    /// Measures an icon, centred in a square of its larger side as the
    /// shell draws it (`alphaBox`). Faint pixels (drop shadows) do not
    /// count.
    pub fn measure(img: &RgbaImage) -> Fit {
        let (w, h) = img.dimensions();
        let side = f64::from(w.max(h));
        if side == 0.0 {
            return Fit::NONE;
        }
        let mut b: Option<(u32, u32, u32, u32)> = None;
        for (x, y, _) in img.enumerate_pixels().filter(|(_, _, p)| p.0[3] >= ALPHA) {
            b = Some(b.map_or((x, y, x, y), |b| {
                (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y))
            }));
        }
        let Some((x0, y0, x1, y1)) = b else {
            return Fit::NONE;
        };
        let (ox, oy) = ((side - f64::from(w)) / 2.0, (side - f64::from(h)) / 2.0);
        Fit::of(
            (f64::from(x0) + ox) / side,
            (f64::from(y0) + oy) / side,
            (f64::from(x1) + 1.0 + ox) / side,
            (f64::from(y1) + 1.0 + oy) / side,
        )
    }

    /// Where the art goes in a tile `side` wide centred on `c` and standing
    /// on `base`: `(x, y, size)` (`fittedRect` for a bottom dock).
    pub fn place(&self, c: f64, base: f64, side: f64) -> (f64, f64, f64) {
        let d = side * self.scale;
        let inset = (1.0 - TARGET) / 2.0 * side;
        (c - d / 2.0, base - inset + (1.0 - self.bottom) * d - d, d)
    }

    /// The square (left, top, side) that centres the art in a box `side`
    /// wide centred at `x`, `y` (a grid's cell).
    pub fn centred(&self, x: f64, y: f64, side: f64) -> (f64, f64, f64) {
        let d = side * self.scale;
        (x - self.centre.0 * d, y - self.centre.1 * d, d)
    }
}
