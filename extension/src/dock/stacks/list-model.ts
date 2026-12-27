/**
 * Pure stack-item status and link classification helpers shared by the
 * dock host's stack page builder (`tiles-model.ts`). Pure logic: no `gi://`
 * imports.
 */

import {type FolderStatus, STATUS_TEXT} from './folder-state.js';

/** What a file item needs to know (`FolderItem`). */
export interface FileFacts {
    directory: boolean;
    symlink: boolean;
    contentType: string;
}

export const LOADING_LABEL = 'Loading…';
export const EMPTY_LABEL = 'No items';

/** A GIO broken symlink: a link whose own type is reported (`inode/symlink`), not a target's. */
export function isBrokenLink(facts: FileFacts): boolean {
    return facts.symlink && facts.contentType === 'inode/symlink';
}

/** Why a folder that is not ready shows nothing ("Folder not found"), or null when it is ready. */
export function statusNote(status: FolderStatus): string | null {
    if (status === 'ready') return null;
    if (status === 'loading') return LOADING_LABEL;
    const text = STATUS_TEXT[status];
    return text.charAt(0).toUpperCase() + text.slice(1);
}
