/**
 * Headless stack tile faces: either a folder icon (with optional glyph)
 * or a pile of the first items' icons, dimmed while a folder is missing
 * or unreadable.
 */

import Gio from 'gi://Gio';

import type {FolderItem} from './folder-read.js';
import type {StackSnapshot} from './folder-stack.js';
import {tileContent} from './folder-state.js';

/** What a stack tile shows. */
export type TileFace =
    | {kind: 'folder'; dimmed: boolean; icon: Gio.Icon; glyph: Gio.Icon | null}
    | {kind: 'pile'; dimmed: boolean; icons: Gio.Icon[]};

const FALLBACK_ICON = 'text-x-generic';

function iconFor(item: FolderItem, thumbnails: ReadonlyMap<string, string | null>): Gio.Icon {
    const thumb = thumbnails.get(item.uri);
    if (thumb) return Gio.FileIcon.new(Gio.File.new_for_path(thumb));
    return item.gicon ?? Gio.ThemedIcon.new(FALLBACK_ICON);
}

/** A folder stack's face: its folder's own icon, or the pile of its first items. */
export function folderFace(snap: StackSnapshot): TileFace {
    const content = tileContent(snap.choices.display, snap);
    return content.kind === 'folder'
        ? {kind: 'folder', dimmed: snap.dimmed, icon: snap.folderIcon, glyph: null}
        : {kind: 'pile', dimmed: snap.dimmed, icons: content.items.map(i => iconFor(i, snap.thumbnails))};
}
