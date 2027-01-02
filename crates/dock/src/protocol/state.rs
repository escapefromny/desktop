//! The dock's surroundings, as the host tells them: the screen, and the
//! settings the program follows.
use serde_json::{Value, json};

use super::fields::Obj;
use super::{
    DecodeError, ICON_SIZE_MAX, ICON_SIZE_MIN, MAGNIFICATION_MAX, MAGNIFICATION_MIN, OPACITY_MAX,
};

type Result<T> = std::result::Result<T, DecodeError>;

/// The primary monitor, in logical pixels, and its work area from the
/// monitor's corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    /// x, y, width, height.
    pub work: [f64; 4],
}

/// The settings the program follows itself; the host follows the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// Resting icon size, 16 to 128.
    pub icon_size: u32,
    /// The size icons grow to, 0 for none, else 16 to 128.
    pub magnification: u32,
    pub show_indicators: bool,
    /// Bounce an app's tile while it starts.
    pub animate_opening: bool,
    /// Of the dock's background, in percent: 0 is none of it, 100 hides what
    /// is behind.
    pub opacity: u32,
    /// The same of a stack's that opens as a grid.
    pub grid_opacity: u32,
}

impl Screen {
    pub(crate) fn decode(o: &Obj<'_>) -> Result<Screen> {
        let (width, height) = (
            o.number("width", 0.0, true)?,
            o.number("height", 0.0, true)?,
        );
        let scale = o.number("scale", 0.0, true)?;
        let work = o.list("work", |at| at.number(f64::MIN, false))?;
        let work: [f64; 4] = work
            .try_into()
            .map_err(|_| DecodeError::field("work", "expected 4 numbers"))?;
        for i in [2, 3] {
            if work[i] < 0.0 {
                return Err(DecodeError::field(
                    format!("work[{i}]"),
                    "expected a number at least 0",
                ));
            }
        }
        Ok(Screen {
            width,
            height,
            scale,
            work,
        })
    }

    pub(crate) fn encode(&self) -> Value {
        json!({"width": self.width, "height": self.height, "scale": self.scale, "work": self.work})
    }
}

impl Config {
    pub(crate) fn decode(o: &Obj<'_>) -> Result<Config> {
        let icon_size = o.uint("iconSize", ICON_SIZE_MIN, ICON_SIZE_MAX)?;
        let magnification = o.uint("magnification", 0, MAGNIFICATION_MAX)?;
        if magnification != 0 && magnification < MAGNIFICATION_MIN {
            let detail = format!("expected 0 or {MAGNIFICATION_MIN} to {MAGNIFICATION_MAX}");
            return Err(DecodeError::field("magnification", detail));
        }
        Ok(Config {
            icon_size,
            magnification,
            show_indicators: o.bool("showIndicators")?,
            animate_opening: o.bool("animateOpening")?,
            opacity: o.uint("opacity", 0, OPACITY_MAX)?,
            grid_opacity: o.uint("gridOpacity", 0, OPACITY_MAX)?,
        })
    }

    pub(crate) fn encode(&self) -> Value {
        json!({
            "iconSize": self.icon_size,
            "magnification": self.magnification,
            "showIndicators": self.show_indicators,
            "animateOpening": self.animate_opening,
            "opacity": self.opacity,
            "gridOpacity": self.grid_opacity,
        })
    }
}
