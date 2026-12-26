//! Icons from the paths the host sends, at the size they are drawn, maybe
//! normalized (`dock-icon-normalize-skip`).
use std::path::Path;

use super::cache::Cache;
use super::raster::raster;
use super::{Picture, picture, straight};
use crate::geometry::fit::Fit;
use crate::log;

#[derive(Clone, Debug)]
pub struct Icon {
    pub image: Picture,
    pub fit: Fit,
}

/// Icons a loader keeps: more than a dock and a big stack show at once.
pub const CACHE: usize = 1500;

/// The largest square an icon is drawn into, in pixels.
pub const MAX_PX: u32 = 1024;

/// The longest path Linux opens (`PATH_MAX`): a longer one cannot be an
/// icon, and is not kept in a cache.
pub const MAX_PATH: usize = 4096;

/// Loads and keeps icons, by path, size and whether they are normalized.
pub type Icons = Cache<(String, u32, bool), Option<Icon>>;

pub fn cache() -> Icons {
    Cache::new(CACHE)
}

/// The side, in pixels, of a picture `logical` wide at `scale`.
pub fn pixels(logical: f64, scale: f64) -> u32 {
    let px = (logical * scale).ceil();
    if px.is_finite() {
        px.clamp(1.0, f64::from(MAX_PX)) as u32
    } else {
        MAX_PX
    }
}

/// The icon at `path`, `px` on a side; `normalize`: scaled so every icon
/// looks the same size. `None` for no path, and for a file that cannot be
/// drawn (logged once per path).
pub fn load(path: &str, px: u32, normalize: bool) -> Option<Icon> {
    if path.is_empty() {
        return None;
    }
    let file = Path::new(path);
    if !file.is_absolute() {
        log::once(
            path,
            format_args!("icon {} is not an absolute path", log::shown(path)),
        );
        return None;
    }
    // Symbolic icons are drawn in the text colour, as the shell does.
    let symbolic = path.contains("-symbolic");
    let draw = |px: u32| match raster(file, px) {
        Ok(map) => {
            let mut img = straight(&map);
            if symbolic {
                img.pixels_mut().for_each(|p| p.0 = [255, 255, 255, p.0[3]]);
            }
            Some(img)
        }
        Err(e) => {
            log::once(
                path,
                format_args!("could not draw the icon {}: {e}", log::shown(path)),
            );
            None
        }
    };
    let px = px.clamp(1, MAX_PX);
    let mut img = draw(px)?;
    if !normalize {
        return Some(Icon {
            image: picture(img),
            fit: Fit::NONE,
        });
    }
    let fit = Fit::measure(&img);
    if fit.scale > 1.0 {
        // Drawn larger than its tile, so made larger too.
        img = draw(pixels(f64::from(px), fit.scale))?;
    }
    Some(Icon {
        image: picture(img),
        fit,
    })
}

/// [`load`] through `cache`. A path too long to load is not kept: the
/// cache holds at most [`CACHE`] paths of at most [`MAX_PATH`] bytes.
pub fn cached(cache: &mut Icons, path: &str, px: u32, normalize: bool) -> Option<Icon> {
    if path.len() > MAX_PATH {
        return load(path, px, normalize);
    }
    let key = (path.to_string(), px, normalize);
    cache.get_or(key, || load(path, px, normalize))
}
