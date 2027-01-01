//! Icons from the paths the host sends, at the size they are drawn, maybe
//! normalized (`dock-icon-normalize-skip`).
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use super::cache::Cache;
use super::raster::raster;
use super::{Picture, inked, picture, straight};
use crate::geometry::fit::Fit;
use crate::log;

#[derive(Clone, Debug)]
pub struct Icon {
    pub image: Picture,
    /// A symbolic one has only a shape, drawn white, and this is it in black
    /// for a light ground.
    pub dark: Option<Picture>,
    pub fit: Fit,
}

impl Icon {
    /// The one to draw on a ground that is `light`, or not.
    pub fn on(&self, light: bool) -> Picture {
        let dark = self.dark.as_ref().filter(|_| light);
        dark.unwrap_or(&self.image).clone()
    }

    /// The bytes of its pixels.
    pub fn bytes(&self) -> usize {
        let pixels = |p: &Picture| p.as_bytes(0).map_or(0, <[u8]>::len);
        pixels(&self.image) + self.dark.as_ref().map_or(0, pixels)
    }
}

/// Icons a loader keeps: more than a dock and a big stack show at once.
pub const CACHE: usize = 1500;

/// The most memory a loader's pictures take that nothing shows any more,
/// kept in case they are shown again: a folder of 200 thumbnails is 20 MB at
/// scale 2, and 1500 of them would be 150, or 375 of the tiles' size.
pub const SPARE: usize = 32 * 1024 * 1024;

/// The largest square an icon is drawn into, in pixels.
pub const MAX_PX: u32 = 1024;

/// The longest path Linux opens (`PATH_MAX`): a longer one cannot be an
/// icon, and is not kept in a cache.
pub const MAX_PATH: usize = 4096;

/// What a file on disk looks like without reading its bytes: its size,
/// modification time, and (on Unix) device and inode, so an icon replaced
/// by rename or rewritten in place is never mistaken for the old one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    id: (u64, u64),
}

/// The file stamp of `path`, or `None` when it is empty, relative, past
/// [`MAX_PATH`], missing or not a regular file.
pub fn stamp(path: &str) -> Option<Stamp> {
    if path.is_empty() || path.len() > MAX_PATH || !Path::new(path).is_absolute() {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    #[cfg(unix)]
    let id = {
        use std::os::unix::fs::MetadataExt;
        (meta.dev(), meta.ino())
    };
    Some(Stamp {
        len: meta.len(),
        modified: meta.modified().ok(),
        #[cfg(unix)]
        id,
    })
}

/// Loads and keeps icons, by path, size and whether they are normalized,
/// together with the file's [`Stamp`] when it was loaded.
pub type Icons = Cache<(String, u32, bool), (Option<Stamp>, Option<Icon>)>;

pub fn cache() -> Icons {
    Cache::new(CACHE, SPARE, |(_, icon)| alone(icon))
}

/// The bytes of a picture that only its cache holds: 0 for one that a tile
/// or a page shows, which forgetting it would not free.
pub fn alone(icon: &Option<Icon>) -> usize {
    match icon {
        Some(i) if Arc::strong_count(&i.image) == 1 => i.bytes(),
        _ => 0,
    }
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
    // Symbolic icons are drawn in the text's colour, as the shell does.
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
    let made = |img, fit| {
        let image = picture(img);
        let dark = symbolic.then(|| inked(&image, gpui::rgb(0))).flatten();
        Some(Icon { image, dark, fit })
    };
    let px = px.clamp(1, MAX_PX);
    let mut img = draw(px)?;
    if !normalize {
        return made(img, Fit::NONE);
    }
    let fit = Fit::measure(&img);
    if fit.scale > 1.0 {
        // Drawn larger than its tile, so made larger too.
        img = draw(pixels(f64::from(px), fit.scale))?;
    }
    made(img, fit)
}

/// [`load`] through `cache`, reloaded when the file's [`Stamp`] on disk
/// changes. An empty path is `None` without touching the cache, and a path
/// too long to load is not kept: the cache holds at most [`CACHE`] paths of
/// at most [`MAX_PATH`] bytes, and [`SPARE`] bytes of pictures not shown.
pub fn cached(cache: &mut Icons, path: &str, px: u32, normalize: bool) -> Option<Icon> {
    if path.is_empty() {
        return None;
    }
    if path.len() > MAX_PATH {
        return load(path, px, normalize);
    }
    let now = stamp(path);
    let key = (path.to_string(), px, normalize);
    cache
        .get_if(
            key,
            |(was, _)| *was == now,
            || (now, load(path, px, normalize)),
        )
        .1
}
