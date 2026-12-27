/**
 * A folder stack's state, as plain data: whether its folder could be read
 * and what its tile says and draws (plan: "a folder that is missing or
 * unreadable keeps its tile, shown dimmed, and its view says why; nothing
 * is removed from the user's list on its own").
 *
 *   loading     the first read has not finished: the folder's icon, its name
 *   ready       read: the items, the folder's icon or the pile
 *   not-found   no such folder (never made, deleted, moved away): dimmed
 *   not-folder  the path is a file, not a folder: dimmed
 *   unreadable  any other read failure (permissions, I/O): dimmed
 *
 * A failed or missing folder keeps its tile and recovers on the next read
 * that succeeds: the folder coming back is a monitor event that re-reads
 * it (`coalesce.ts`). A cancelled read changes nothing (a newer read or
 * teardown replaced it).
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

import {STACK_PILE_ITEMS} from '../tuning.js';
import type {StackDisplay} from './keys.js';
import {takeFirst} from './sort.js';

export type FolderStatus = 'loading' | 'ready' | 'not-found' | 'not-folder' | 'unreadable';

/** Why a read failed, from the GIO error (`readErrorKind` in the shell layer). */
export type ReadError = 'not-found' | 'not-folder' | 'unreadable' | 'cancelled';

export interface FolderState<T> {
    status: FolderStatus;
    /** The folder's shown files in the stack's order (empty unless `ready`). */
    items: readonly T[];
}

export type FolderEvent<T> =
    | {kind: 'read'; items: readonly T[]}
    | {kind: 'failed'; error: ReadError}
    /** The monitor saw the folder itself go (`folder-gone`). */
    | {kind: 'gone'};

export function initialState<T>(): FolderState<T> {
    return {status: 'loading', items: []};
}

/** The state after `event`. Unchanged (the same object) for a cancelled read. */
export function nextState<T>(state: FolderState<T>, event: FolderEvent<T>): FolderState<T> {
    switch (event.kind) {
    case 'read':
        return {status: 'ready', items: event.items};
    case 'failed':
        return event.error === 'cancelled' ? state : {status: event.error, items: []};
    case 'gone':
        return {status: 'not-found', items: []};
    }
}

/** The tile is dimmed: its folder cannot be shown. */
export function isDimmed(status: FolderStatus): boolean {
    return status === 'not-found' || status === 'not-folder' || status === 'unreadable';
}

export const STATUS_TEXT: Readonly<Record<'not-found' | 'not-folder' | 'unreadable', string>> = {
    'not-found': 'folder not found',
    'not-folder': 'not a folder',
    'unreadable': 'folder can’t be read',
};

/** The hover label: the folder's name, with why it cannot be shown when it cannot ("Downloads — folder not found"). */
export function stackLabel(name: string, status: FolderStatus): string {
    if (status === 'loading' || status === 'ready') return name;
    return `${name} — ${STATUS_TEXT[status]}`;
}

/**
 * The name a folder goes by before (or without) its display name: the
 * last part of its path, or the path itself for the root.
 */
export function baseName(path: string): string {
    const parts = path.split('/').filter(p => p !== '');
    return parts.at(-1) ?? path;
}

/** What a stack tile draws. */
export type TileContent<T> =
    | {kind: 'folder'}
    | {kind: 'pile'; items: readonly T[]};

/**
 * Display as Folder draws the folder's own icon. Display as Stack piles
 * the first `STACK_PILE_ITEMS` items in the stack's order; with nothing to
 * pile (still loading, empty, missing or unreadable) it draws the folder's
 * icon too, as macOS does for an empty stack.
 */
export function tileContent<T>(display: StackDisplay, state: FolderState<T>, pile = STACK_PILE_ITEMS): TileContent<T> {
    if (display !== 'stack' || state.status !== 'ready' || state.items.length === 0) return {kind: 'folder'};
    const items = takeFirst(state.items, pile);
    return items.length > 0 ? {kind: 'pile', items} : {kind: 'folder'};
}

/** A cached thumbnail's path (`thumbnail::path`), used only when set and valid (P0.2 d); else null for the themed icon. */
export function thumbnailOf(path: string | null, valid: boolean | null, failed: boolean | null): string | null {
    if (failed === true || valid !== true || path === null || path === '') return null;
    return path;
}
