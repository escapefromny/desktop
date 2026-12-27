/**
 * What a stack's view shows, as the program is told it: the first
 * `GRID_MAX_ITEMS` items with their icons (cached thumbnails for the first
 * `THUMBNAILS` files), and how many there are in all; and a folder opened
 * inside a stack's grid. The mapping is `tiles-model.ts`'s; this does the
 * asynchronous lookups. A cancelled read rejects; the caller drops it.
 */

import Gio from 'gi://Gio';

import {pathOf, themed} from './icons-shell.js';
import type {Display, Item, Page, View} from './protocol-page.js';
import {type DockStackSnapshot, isAppItem, type StackViewItem} from './stacks/dock-stacks.js';
import {readErrorKind, readThumbnail} from './stacks/folder-read.js';
import type {FolderStatus} from './stacks/folder-state.js';
import {fileDoes, fitPage, pageOf, type PageHead} from './tiles-model.js';
import {GRID_MAX_ITEMS} from './tuning.js';

/** Files given their cached thumbnail; past these, their type's icon (the grid shows about this many). */
export const THUMBNAILS = 200;

/** The id the program sends back for `item`: an app's id, a file's URI. */
export function idOf(item: StackViewItem): string {
    return isAppItem(item) ? item.id : item.uri;
}

async function itemOf(item: StackViewItem, i: number, cancellable: Gio.Cancellable): Promise<Item> {
    if (isAppItem(item)) {
        return {id: item.id, label: item.displayName, icon: pathOf(item.gicon) || themed('application-x-executable'), does: 'open', fit: true};
    }
    const thumb = i < THUMBNAILS ? await readThumbnail(item.uri, cancellable) : null;
    return {
        id: item.uri,
        label: item.displayName,
        icon: thumb ?? (pathOf(item.gicon) || themed('text-x-generic')),
        does: fileDoes(item),
        fit: thumb === null,
    };
}

async function page(head: PageHead, status: FolderStatus, items: readonly StackViewItem[],
    cancellable: Gio.Cancellable): Promise<Page> {
    const shown = status === 'ready' ? items.slice(0, GRID_MAX_ITEMS) : [];
    const told = await Promise.all(shown.map((item, i) => itemOf(item, i, cancellable)));
    return pageOf(head, status, told, items.length);
}

/** A stack's own page and how it opens. */
export async function stackPage(snap: DockStackSnapshot, cancellable: Gio.Cancellable):
    Promise<{view: View; display: Display; page: Page}> {
    const uri = snap.kind === 'folder' ? Gio.File.new_for_path(snap.path).get_uri() : null;
    const head: PageHead = {key: snap.key, title: snap.name, uri, kind: snap.kind};
    const {view, display} = snap.choices;
    return {view, display, page: fitPage(await page(head, snap.status, snap.items, cancellable), view, display)};
}

/**
 * The page of the folder `uri` inside the stack `key`; `read` is its
 * items (`DockStacks.readSubfolder`). A failed read is a page with its
 * reason as the note; a cancelled one rejects.
 */
export async function subfolderPage(key: string, title: string, uri: string, read: Promise<readonly StackViewItem[]>,
    cancellable: Gio.Cancellable): Promise<{page: Page; items: readonly StackViewItem[]}> {
    let status: FolderStatus = 'ready';
    let items: readonly StackViewItem[] = [];
    try {
        items = await read;
    } catch (e) {
        const kind = readErrorKind(e);
        if (kind === 'cancelled') throw e;
        status = kind;
    }
    const made = await page({key, title, uri, kind: 'folder'}, status, items, cancellable);
    return {page: fitPage(made, 'grid', 'folder'), items};
}
