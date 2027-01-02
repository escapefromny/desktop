//! The grid: its panel, cells and title, and what it paints.
use super::glass::Glass;
use super::ops::{Op, Outline, Turn};
use super::{ARROW, Target};
use crate::art::icons::Icon;
use crate::art::page::{Label, Page};
use crate::geometry::grid::*;
use crate::geometry::rect;
use crate::protocol::Screen;

const CHEVRON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path d="M10 3 5 8l5 5" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"##;
const CIRCLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50"><circle cx="25" cy="25" r="24.5" fill="none" stroke="#000"/></svg>"##;

#[derive(Debug)]
struct Cell {
    label: Label,
    /// The control has a ring instead.
    icon: Option<Option<Icon>>,
}

#[derive(Debug)]
pub struct GridBody {
    layout: Layout,
    cells: Vec<Cell>,
    title: Label,
    note: Option<Label>,
    back: bool,
    scroll: f64,
    /// Where the pointer points: the middle of the tile.
    tip: f64,
}

impl GridBody {
    /// Lays out `page` above the tile centred at `tile`; `back`: it is a
    /// folder inside the stack. Slow (text): off the UI thread.
    pub fn build(page: &Page, back: bool, tile: (f64, f64), screen: &Screen) -> GridBody {
        let mut cells: Vec<_> = page
            .items
            .iter()
            .map(|i| Cell {
                label: i.label.clone(),
                icon: Some(i.icon.clone()),
            })
            .collect();
        let control = page.control(page.items.len());
        let scale = screen.scale;
        cells.extend(control.map(|c| Cell {
            label: Label::grid(&c, LABEL_FONT, LABEL_MAX, scale),
            icon: None,
        }));
        let layout = layout(
            cells.len(),
            page.note.is_some(),
            tile.0,
            tile.1,
            screen.work,
        );
        let title = Label::grid(
            &page.title,
            TITLE_FONT,
            (layout.width - 2.0 * (PAD_SIDE + BACK)).max(1.0),
            scale,
        );
        let note = page.note.as_ref().map(|n| {
            Label::grid(
                n,
                LABEL_FONT,
                (layout.width - 2.0 * PAD_SIDE).max(1.0),
                scale,
            )
        });
        let edge = CORNER + POINTER.0 / 2.0;
        let tip = tile
            .0
            .max(layout.x + edge)
            .min(layout.x + layout.width - edge);
        GridBody {
            layout,
            cells,
            title,
            note,
            back,
            scroll: 0.0,
            tip,
        }
    }

    /// With its words in `glass`'s colour. They are made white, and kept so
    /// with the page, as it may be opened in another look.
    pub fn inked(mut self, glass: &Glass) -> GridBody {
        let labels = self.cells.iter_mut().map(|c| &mut c.label);
        labels
            .chain([&mut self.title])
            .chain(&mut self.note)
            .for_each(|l| l.inked(glass.text));
        self
    }

    pub fn cells(&self) -> usize {
        self.cells.len()
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn scrolled(&self) -> f64 {
        self.scroll
    }

    /// Whether `p` is on the panel (or its pointer).
    pub fn contains(&self, p: (f64, f64)) -> bool {
        let l = &self.layout;
        p.0 >= l.x && p.0 < l.x + l.width && p.1 >= l.y && p.1 < l.y + l.height + POINTER.1
    }

    fn back_at(&self) -> (f64, f64) {
        let h = self.title.line.height;
        (PAD_SIDE, title_top(h) + h / 2.0 - BACK / 2.0)
    }

    pub fn hit(&self, p: (f64, f64)) -> Option<Target> {
        let l = &self.layout;
        let (x, y) = (p.0 - l.x, p.1 - l.y);
        let (bx, by) = self.back_at();
        if self.back && x >= bx && x < bx + BACK && y >= by && y < by + BACK {
            return Some(Target::Back);
        }
        let (x, y) = (x - l.cells_left, y - l.cells_top);
        if !(x >= 0.0 && x < l.columns as f64 * PITCH && y >= 0.0 && y < l.viewport) {
            return None;
        }
        let row = ((y + self.scroll) / PITCH) as usize;
        let i = row
            .saturating_mul(l.columns)
            .saturating_add((x / PITCH) as usize);
        (i < self.cells.len()).then_some(Target::Item(i))
    }

    /// Scrolls by `by` pixels (positive is up, as a wheel turned away).
    pub fn scroll(&mut self, by: f64) {
        if by.is_finite() {
            self.scroll = (self.scroll - by).clamp(0.0, self.layout.scroll_max());
        }
    }

    /// The cell an arrow key goes to (the extension's `gridMove`), scrolled
    /// into view.
    pub fn step(&mut self, from: Option<Target>, key: &str) -> Option<Target> {
        let (n, c) = (self.cells.len(), self.layout.columns.max(1));
        let to = match from {
            _ if n == 0 => return None,
            Some(Target::Item(i)) if i < n => match key {
                "left" => (i % c > 0).then(|| i - 1),
                "right" => (i % c + 1 < c && i + 1 < n).then_some(i + 1),
                "up" if i >= c => Some(i - c),
                "up" => return self.back.then_some(Target::Back),
                "down" => (i - i % c + c < n).then(|| (i + c).min(n - 1)),
                _ => None,
            },
            _ => Some(0),
        }?;
        self.scroll = reveal(&self.layout, to, self.scroll);
        Some(Target::Item(to))
    }

    /// Everything, grown to `s` out of the panel's bottom edge above the
    /// tile.
    pub fn ops(&self, s: f64, hot: Option<Target>, glass: &Glass) -> Vec<Op> {
        if s < 0.005 {
            return vec![];
        }
        let l = &self.layout;
        let (px, py) = (self.tip, l.y + l.height);
        // From the panel's corner to the window.
        let at = |x: f64, y: f64, w: f64, h: f64| {
            rect(
                px + (l.x + x - px) * s,
                py + (l.y + y - py) * s,
                w * s,
                h * s,
            )
        };
        let words = |label: &Label, x: f64, y: f64| {
            label
                .bitmap
                .clone()
                .map(|i| Op::Image(at(x, y, label.line.width, label.line.height), i))
        };
        let glyph = |cx: f64, cy: f64, side: f64, key: &str, svg: &str| {
            let r = rect(-side / 2.0, -side / 2.0, side, side);
            let centre = (px + (l.x + cx - px) * s, py + (l.y + cy - py) * s);
            let turn = Turn {
                centre,
                degrees: 0.0,
                scale: s,
                pivot: (0.0, 0.0),
            };
            Op::Svg {
                at: r,
                key: key.into(),
                svg: svg.into(),
                color: glass.sign,
                turn,
            }
        };
        let outline = Outline {
            x: px + (l.x - px) * s,
            y: py - l.height * s,
            width: l.width * s,
            height: l.height * s,
            radius: CORNER * s,
            tip: (px, POINTER.0 / 2.0 * s, POINTER.1 * s),
        };
        let mut ops = vec![
            Op::Panel(outline, None, glass.panel),
            Op::Panel(outline.inset(0.5 * s), Some(s), glass.panel_edge),
            Op::Panel(outline.inset(1.5 * s), Some(s), glass.shine),
        ];
        let title = &self.title.line;
        ops.extend(words(
            &self.title,
            (l.width - title.width) / 2.0,
            title_top(title.height),
        ));
        if self.back {
            let (x, y) = self.back_at();
            if hot == Some(Target::Back) {
                ops.push(Op::Box(
                    at(x, y, BACK, BACK),
                    HIGHLIGHT_RADIUS * s,
                    glass.hover,
                ));
            }
            ops.push(glyph(x + BACK / 2.0, y + BACK / 2.0, 16.0, "back", CHEVRON));
        }
        if let Some(n) = &self.note {
            ops.extend(words(
                n,
                (l.width - n.line.width) / 2.0,
                l.note_top + (NOTE - n.line.height) / 2.0,
            ));
        }
        let mut cells = vec![];
        let columns = l.columns.max(1);
        for (i, cell) in self.cells.iter().enumerate() {
            let x = l.cells_left + (i % columns) as f64 * PITCH;
            let y = l.cells_top + (i / columns) as f64 * PITCH - self.scroll;
            if y + 1.5 * PITCH < l.cells_top || y > l.cells_top + l.viewport {
                continue;
            }
            let (cx, cy) = (x + PITCH / 2.0, y + PITCH / 2.0);
            let line = &cell.label.line;
            if hot == Some(Target::Item(i)) {
                let (hx, hy, side) = highlight(line.ascent, line.height);
                cells.push(Op::Box(
                    at(x + hx, y + hy, side, side),
                    HIGHLIGHT_RADIUS * s,
                    glass.hover,
                ));
            }
            match &cell.icon {
                Some(Some(icon)) => {
                    let (x, y, d) = icon.fit.centred(cx, cy, ICON);
                    cells.push(Op::Image(at(x, y, d, d), icon.on(glass.light)));
                }
                Some(None) => {}
                None => {
                    cells.push(glyph(cx, cy, RING, "grid ring", CIRCLE));
                    cells.push(glyph(cx, cy, RING * 0.4, "grid arrow", ARROW));
                }
            }
            cells.extend(words(
                &cell.label,
                cx - line.width / 2.0,
                cy + label_top(line.ascent),
            ));
        }
        if l.rows > 0 {
            ops.push(Op::Clip(at(0.0, l.cells_top, l.width, l.viewport), cells));
        }
        if l.content > l.viewport {
            let room = l.viewport - 12.0;
            let (tall, down) = (
                room * l.viewport / l.content,
                room * self.scroll / l.content,
            );
            ops.push(Op::Box(
                at(l.width - 9.0, l.cells_top + 4.0 + down, 5.0, tall),
                2.5 * s,
                glass.scrollbar,
            ));
        }
        ops
    }
}
