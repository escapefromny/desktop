/**
 * Where the program's dock is on the screen, as far as the host needs to
 * know: the strip it reserves, where its window goes, the part of the
 * screen that is the dock's (`reach`: the overview lets go of its grab
 * only there), where a tile's icon is, what the program is told of the
 * screen, and where a pinned app dropped at a point lands. Pure.
 */

import type {Rect} from './geometry.js';
import type {Screen, Tile} from './protocol-tiles.js';

/** The program's icon size at rest, logical px. */
export const ICON = 48;
/** The space between two tiles. */
export const GAP = 6;
/** The dock's padding round its tiles. */
export const PADDING = 6;
/** Between the dock and the screen edge. */
export const EDGE_MARGIN = 4;
/** A separator's width, its spaces included. */
export const SEPARATOR = 12;
/** A tile's width with the space after it. */
export const SLOT = ICON + GAP;
/** The strip maximized windows keep out of: the dock at rest and its margin. */
export const RESERVED = PADDING + ICON + PADDING + EDGE_MARGIN;

/** A tile's width with the space after it at `iconSize`. */
export function slotFor(iconSize = ICON): number {
    return iconSize + GAP;
}

/** The strip maximized windows keep out of at `iconSize`: the dock at rest and its margin. */
export function reservedFor(iconSize = ICON): number {
    return PADDING + iconSize + PADDING + EDGE_MARGIN;
}

/** The dock's width for these tiles. */
export function dockWidth(tiles: readonly Pick<Tile, 'kind'>[], iconSize = ICON): number {
    const slot = slotFor(iconSize);
    return 2 * PADDING + tiles.reduce((w, t) => w + (t.kind === 'separator' ? SEPARATOR : slot), 0);
}

/**
 * The dock's part of the screen: as wide as its tiles, centred in its
 * window `frame`, at the frame's bottom; as tall as the band at rest, or,
 * with `magnified`, as tall as the icons grow (`magnification` px, 0 for
 * none). Null without a window.
 */
export function reachOf(frame: Rect | null, tiles: readonly Pick<Tile, 'kind'>[], magnified: boolean,
    magnification: number, iconSize = ICON): Rect | null {
    if (!frame) return null;
    const width = dockWidth(tiles, iconSize);
    const reserved = reservedFor(iconSize);
    const height = magnified ? reserved + Math.max(0, magnification - iconSize) : reserved;
    return {x: frame.x + (frame.width - width) / 2, y: frame.y + frame.height - height, width, height};
}

/**
 * Where the icon of the tile `key` is on the screen with the dock at rest
 * in `reach` (`reachOf`, not magnified), in whole px. Null without a dock
 * window or such a tile.
 */
export function iconRect(reach: Rect | null, tiles: readonly Pick<Tile, 'kind' | 'key'>[], key: string,
    iconSize = ICON): Rect | null {
    const i = tiles.findIndex(t => t.key === key);
    if (!reach || i < 0) return null;
    // The dock's width up to the tile holds both paddings: one too many.
    const x = reach.x + dockWidth(tiles.slice(0, i), iconSize) - PADDING + GAP / 2;
    const y = reach.y + reach.height - EDGE_MARGIN - PADDING - iconSize;
    return {x: Math.round(x), y: Math.round(y), width: iconSize, height: iconSize};
}

/** Whether (x, y) is in `r` (left and top edges in, right and bottom out). */
export function inside(r: Rect | null, x: number, y: number): boolean {
    return r !== null && x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
}

/**
 * Where the dock window's frame goes: along the bottom of the monitor, its
 * left edge on the monitor's. The program makes its window as wide as the
 * screen it is told and centres the dock in it, so the frame in place spans
 * the monitor.
 */
export function windowPlace(monitor: Rect, frame: {height: number}): {x: number; y: number} {
    return {x: monitor.x, y: monitor.y + monitor.height - frame.height};
}

/** The shell's own strip along the bottom of the monitor that keeps maximized windows off the dock. */
export function strutRect(monitor: Rect, iconSize = ICON): Rect {
    const reserved = reservedFor(iconSize);
    return {x: monitor.x, y: monitor.y + monitor.height - reserved, width: monitor.width, height: reserved};
}

/** What the program is told: the monitor's size and scale, and its work area from the monitor's corner. */
export function screenOf(monitor: Rect, work: Rect, scale: number): Screen {
    return {
        width: monitor.width, height: monitor.height, scale,
        work: [work.x - monitor.x, work.y - monitor.y, work.width, work.height],
    };
}

export function sameScreen(a: Screen | null, b: Screen | null): boolean {
    if (a === null || b === null) return a === b;
    return a.width === b.width && a.height === b.height && a.scale === b.scale && a.work.every((v, i) => v === b.work[i]);
}
