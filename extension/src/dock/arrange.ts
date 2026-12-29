/**
 * Tiles dragged along the program's dock and off it: what each tile lets a
 * drag do (its `drag`, which the program follows), whether a drop it
 * reports makes sense, and the change to the pinned apps or the stacks a
 * drop is. A place is said as the tile it is before, so it holds however
 * the order changed since the program last heard. Pure.
 */

import type {FavoriteChange} from './favorites.js';
import type {DockItem} from './model.js';
import type {Drag, Tile} from './protocol-tiles.js';
import type {StackEdit} from './stacks/edit.js';

export interface DragFacts {
    /** The favorites list can be written. */
    readonly favoritesWritable: boolean;
    /** The app is only a window, with no `.desktop` file to pin. */
    readonly windowBacked: boolean;
}

/** What dragging `item`'s tile does. */
export function dragOf(item: DockItem, facts: DragFacts): Drag {
    switch (item.kind) {
    case 'app':
        if (!facts.favoritesWritable) return 'none';
        if (item.pinned) return 'pinned';
        return facts.windowBacked ? 'none' : 'pin';
    case 'stack':
        // The Applications stack is always the first (DK-42).
        return item.stack === 'folder' ? 'stack' : 'remove';
    default:
        return 'none';
    }
}

/** A tile's `drag`; a separator has none. */
function dragIn(tiles: ReadonlyMap<string, Tile>, key: string): Drag {
    const tile = tiles.get(key);
    return !tile || tile.kind === 'separator' ? 'none' : tile.drag;
}

/** Whether `key` may be dropped before `before` (null: after the last of those it goes among). */
export function mayArrange(tiles: ReadonlyMap<string, Tile>, key: string, before: string | null): boolean {
    const drag = dragIn(tiles, key);
    if (drag !== 'pinned' && drag !== 'pin' && drag !== 'stack') return false;
    const among = drag === 'pin' ? 'pinned' : drag;
    return before === null || (before !== key && dragIn(tiles, before) === among);
}

/** Whether `key` may be dragged off the dock. */
export function mayRemove(tiles: ReadonlyMap<string, Tile>, key: string): boolean {
    return ['pinned', 'stack', 'remove'].includes(dragIn(tiles, key));
}

/** What a drop changes: the pinned apps, the folder stacks, or the Applications stack's switch. */
export type Rearrangement =
    | {readonly kind: 'favorites'; readonly change: FavoriteChange}
    | {readonly kind: 'stacks'; readonly edit: StackEdit}
    | {readonly kind: 'applications-off'};

/** The place of `before` in `keys` without `key`: at the end for null, or when it has gone since. */
function placeOf(keys: readonly string[], key: string, before: string | null): number {
    const rest = keys.filter(k => k !== key);
    const at = before === null ? -1 : rest.indexOf(before);
    return at < 0 ? rest.length : at;
}

/** Dropping `key` before `before`, in a dock of `items` now, or null when `key` has nowhere to go. */
export function arranged(items: readonly DockItem[], key: string, before: string | null): Rearrangement | null {
    const item = items.find(i => i.key === key);
    if (item?.kind === 'app') {
        const pinned = items.filter(i => i.kind === 'app' && i.pinned).map(i => i.key);
        const pos = placeOf(pinned, key, before);
        return {kind: 'favorites', change: {kind: item.pinned ? 'move' : 'add', appId: item.appId, pos}};
    }
    if (item?.kind === 'stack' && item.stack === 'folder') {
        const folders = items.filter(i => i.kind === 'stack' && i.stack === 'folder').map(i => i.key);
        return {kind: 'stacks', edit: {kind: 'move', path: item.path, to: placeOf(folders, key, before)}};
    }
    return null;
}

/** Dragging `key` off the dock, or null when it does not go. */
export function removed(items: readonly DockItem[], key: string): Rearrangement | null {
    const item = items.find(i => i.key === key);
    if (item?.kind === 'app' && item.pinned) return {kind: 'favorites', change: {kind: 'remove', appId: item.appId}};
    if (item?.kind !== 'stack') return null;
    return item.stack === 'folder' ? {kind: 'stacks', edit: {kind: 'remove', path: item.path}} : {kind: 'applications-off'};
}
