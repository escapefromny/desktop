//! What a stack (or a folder inside one) shows, with its pictures made.
use std::collections::HashSet;
use std::sync::Arc;

use gpui::Rgba;

use super::icons::{self, Icon, Icons};
use super::text::{self, Line};
use super::{Picture, inked};
use crate::geometry::{fan, grid};
use crate::protocol::{self, Display, Does, PageKind, View};

/// The fan turns its labels, so it wants outlines; the grid wants bitmaps.
#[derive(Clone, Debug)]
pub struct Label {
    pub line: Line,
    pub bitmap: Option<Picture>,
}

impl Label {
    pub fn fan(text: &str) -> Label {
        Label {
            line: text::line(text, fan::FONT, fan::PILL_MAX - 2.0 * fan::PILL_PAD),
            bitmap: None,
        }
    }

    pub fn grid(text: &str, size: f64, max: f64, scale: f64) -> Label {
        let line = text::line(text, size, max);
        Label {
            bitmap: line.bitmap(scale),
            line,
        }
    }

    /// Made white, and drawn in `color`.
    pub fn inked(&mut self, color: Rgba) {
        if let Some(inked) = self.bitmap.as_ref().and_then(|b| inked(b, color)) {
            self.bitmap = Some(inked);
        }
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub icon: Option<Icon>,
    pub does: Does,
    pub label: Label,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub key: String,
    pub title: String,
    pub uri: Option<String>,
    pub apps: bool,
    /// The folder is there, so it can be opened in Files.
    pub usable: bool,
    pub note: Option<String>,
    pub total: usize,
    pub items: Vec<Item>,
    pub fan: bool,
    /// The tile shows a pile, not a folder (a pile's fan closes faster).
    pub pile: bool,
    /// The display scale its pictures were made for.
    pub scale: f64,
}

/// The control's text after `shown` of `total` items.
pub fn control_text(apps: bool, usable: bool, total: usize, shown: usize) -> Option<String> {
    let more = total.saturating_sub(shown);
    match (apps, more) {
        (true, 0) => None,
        (true, n) => Some(format!("{n} more in Applications")),
        _ if !usable => None,
        (false, 0) => Some("Open in Files".into()),
        (false, n) => Some(format!("{n} more in Files")),
    }
}

impl Page {
    /// The control after `shown` items, if there is one.
    pub fn control(&self, shown: usize) -> Option<String> {
        control_text(self.apps, self.usable, self.total, shown)
    }

    /// About how much memory the page holds, in bytes: its text and its
    /// pictures' pixels, each icon once however many items share it.
    pub fn bytes(&self) -> usize {
        let text = |s: &str| s.len();
        let pixels = |p: &Picture| p.as_bytes(0).map_or(0, <[u8]>::len);
        let mut icons = HashSet::new();
        let items = self.items.iter().map(|i| {
            let icon = i
                .icon
                .as_ref()
                .filter(|c| icons.insert(Arc::as_ptr(&c.image)));
            size_of::<Item>()
                + text(&i.id)
                + text(&i.name)
                + text(&i.label.line.svg)
                + text(&i.label.line.text)
                + i.label.bitmap.as_ref().map_or(0, pixels)
                + icon.map_or(0, Icon::bytes)
        });
        let items: usize = items.sum();
        size_of::<Page>()
            + text(&self.key)
            + text(&self.title)
            + self.uri.as_deref().map_or(0, text)
            + self.note.as_deref().map_or(0, text)
            + items
    }

    /// A folder inside this one that is still being read.
    pub fn loading(&self, title: &str, uri: &str) -> Page {
        Page {
            key: self.key.clone(),
            title: title.into(),
            uri: Some(uri.into()),
            apps: false,
            usable: true,
            note: Some("Loading…".into()),
            total: 0,
            items: vec![],
            fan: false,
            pile: self.pile,
            scale: self.scale,
        }
    }
}

/// The file stamps of the icons [`prepare`] draws for `page` and `view`.
pub fn stamps(page: &protocol::Page, view: View) -> Vec<Option<icons::Stamp>> {
    let most = if view == View::Fan {
        fan::MAX_ITEMS
    } else {
        grid::MAX_ITEMS
    };
    page.items
        .iter()
        .take(most)
        .map(|i| icons::stamp(&i.icon))
        .collect()
}

/// `page`'s pictures, at `scale`, for a fan or a grid (`List` opens as a
/// grid). A fan shows at most [`fan::MAX_ITEMS`] items, a grid
/// [`grid::MAX_ITEMS`]; the control counts the rest.
pub fn prepare(
    page: &protocol::Page,
    view: View,
    display: Display,
    scale: f64,
    cache: &mut Icons,
) -> Page {
    let is_fan = view == View::Fan;
    let (most, side) = if is_fan {
        (fan::MAX_ITEMS, fan::ICON)
    } else {
        (grid::MAX_ITEMS, grid::ICON)
    };
    let px = icons::pixels(side, scale);
    let items = page.items.iter().take(most).map(|i| {
        // The fan draws icons as they come; the grid makes them one size.
        let fit = !is_fan && i.fit;
        let label = if is_fan {
            Label::fan(&i.label)
        } else {
            Label::grid(&i.label, grid::LABEL_FONT, grid::LABEL_MAX, scale)
        };
        Item {
            id: i.id.clone(),
            name: i.label.clone(),
            icon: icons::cached(cache, &i.icon, px, fit),
            does: i.does,
            label,
        }
    });
    Page {
        key: page.key.clone(),
        title: page.title.clone(),
        uri: page.uri.clone(),
        apps: page.kind == PageKind::Applications,
        usable: page.usable,
        note: page.note.clone(),
        total: (page.total as usize).max(page.items.len()),
        items: items.collect(),
        fan: is_fan,
        pile: display == Display::Stack,
        scale,
    }
}

/// [`prepare`], shared.
pub fn prepared(
    page: &protocol::Page,
    view: View,
    display: Display,
    scale: f64,
    cache: &mut Icons,
) -> Arc<Page> {
    Arc::new(prepare(page, view, display, scale, cache))
}
