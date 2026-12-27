/**
 * Apps dragged onto the program's dock in the overview (from the app grid
 * or a search) are pinned where they are dropped, or moved there when
 * they already are; the dock opens a gap there while the drag is over it.
 * These drags are the shell's own, so the program's window never sees
 * them; the host works out the place from the pointer. Pure.
 */

import type {FavoriteChange} from './favorites.js';
import type {Rect} from './geometry.js';
import type {Tile} from './protocol-tiles.js';
import {ICON, PADDING, slotFor} from './reach.js';

/** What a drag source carries, if it is an app: the shell's app icons have `app`, a `Shell.App`. */
export interface DraggedApp {
    readonly id: string;
    readonly windowBacked: boolean;
}

/** The app a drag carries, or null for anything else (a window preview, a file). */
export function draggedApp(source: unknown): DraggedApp | null {
    const app = (source as {app?: unknown} | null)?.app as {get_id?: unknown; is_window_backed?: unknown} | undefined;
    if (!app || typeof app.get_id !== 'function' || typeof app.is_window_backed !== 'function') return null;
    try {
        const id = (app.get_id as () => unknown).call(app);
        if (typeof id !== 'string' || id === '') return null;
        return {id, windowBacked: (app.is_window_backed as () => unknown).call(app) === true};
    } catch {
        return null;
    }
}

/** The place among `count` pinned tiles nearest to `x`, from the first one's left edge. */
export function placeAt(x: number, count: number, iconSize = ICON): number {
    return Math.max(0, Math.min(count, Math.round(x / slotFor(iconSize))));
}

/** What dropping at `place` does to an app pinned at `own` (-1: it is not), or null when nothing would change. */
export function changeFor(appId: string, own: number, place: number): FavoriteChange | null {
    if (own < 0) return {kind: 'add', appId, pos: place};
    if (place === own || place === own + 1) return null;
    // Counted without itself.
    return {kind: 'move', appId, pos: place > own ? place - 1 : place};
}

export interface DropFacts {
    readonly app: DraggedApp | null;
    /** The favorites list can be written. */
    readonly writable: boolean;
    readonly pointerX: number;
    /** The dock's part of the screen (`reachOf`), or null with no window. */
    readonly reach: Rect | null;
    /** The tiles the program was last told of. */
    readonly tiles: readonly Pick<Tile, 'kind' | 'key'>[];
    /** Pinned app ids in order. */
    readonly pinned: readonly string[];
    /** Resting icon size in logical px (defaults to `ICON`). */
    readonly iconSize?: number;
}

/**
 * Where a drop at the pointer lands and what it changes, or null when the
 * dock takes nothing here: not an app, a window-backed one (no `.desktop`
 * to pin), favorites locked, or the pointer more than a tile beyond the
 * dock's ends (the gap makes the dock a tile wider). `gap` is the tile
 * index the program opens the gap before: pinned apps follow Show Apps.
 */
export function dropPlan(f: DropFacts): {gap: number; change: FavoriteChange | null} | null {
    const app = f.app;
    const reach = f.reach;
    if (!app || app.windowBacked || !f.writable || !reach) return null;
    const iconSize = f.iconSize ?? ICON;
    const slot = slotFor(iconSize);
    if (f.pointerX < reach.x - slot || f.pointerX > reach.x + reach.width + slot) return null;
    const lead = f.tiles.length > 0 && f.tiles[0].key === 'show-apps' ? 1 : 0;
    const place = placeAt(f.pointerX - reach.x - PADDING - lead * slot, f.pinned.length, iconSize);
    return {gap: lead + place, change: changeFor(app.id, f.pinned.indexOf(app.id), place)};
}
