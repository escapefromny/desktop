/**
 * The Trash item's logic: whether the trash is full (for its icon and the
 * Empty Trash entry) and emptying it, over a small file-system interface
 * so the same code runs on GIO (`trash.ts`) and under the Node unit tests.
 *
 * Emptying deletes each item of each root. An item that cannot be deleted
 * as it is and is a directory (a plain directory that is not empty) has its
 * children deleted first, the same way, and is then deleted again. GVfs's
 * `trash:///` deletes a top-level item with everything in it at once, and
 * refuses changes inside one, so it never needs the second step. Nothing
 * here throws: failures are counted and the walk goes on.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

import {TRASH_FULL_ICON, TRASH_ICON} from './tuning.js';

export interface TrashEntry<F> {
    file: F;
    directory: boolean;
}

export interface TrashFs<F> {
    /** The entries of a directory. */
    children(dir: F): Promise<TrashEntry<F>[]>;
    /** Deletes one file or empty directory. */
    remove(file: F): Promise<void>;
    /** Whether a directory has at least one entry. */
    hasAny(dir: F): Promise<boolean>;
}

export interface EmptyResult {
    /** Entries deleted, at any depth. */
    removed: number;
    /** Entries that could not be deleted or listed. */
    failed: number;
    /** The first error met, for the log. */
    firstError: unknown;
}

export function trashIconName(full: boolean): string {
    return full ? TRASH_FULL_ICON : TRASH_ICON;
}

/** Deletes every entry of every root (the roots themselves stay). */
export async function emptyTrash<F>(fs: TrashFs<F>, roots: readonly F[]): Promise<EmptyResult> {
    const result: EmptyResult = {removed: 0, failed: 0, firstError: null};
    const fail = (e: unknown) => {
        result.failed++;
        if (result.firstError === null) result.firstError = e;
    };
    const removeAll = async (dir: F) => {
        let entries: TrashEntry<F>[];
        try {
            entries = await fs.children(dir);
        } catch (e) {
            fail(e);
            return;
        }
        for (const entry of entries) await removeEntry(entry);
    };
    const removeEntry = async (entry: TrashEntry<F>) => {
        try {
            await fs.remove(entry.file);
            result.removed++;
            return;
        } catch (e) {
            // Only a real directory is ever listed. Entries are typed without
            // following symlinks, so a symlink to a directory is not one: if
            // its delete fails (say its own directory is read-only), listing
            // it would follow the link out of the Trash and delete the files
            // it points at.
            if (!entry.directory) {
                fail(e);
                return;
            }
        }
        await removeAll(entry.file);
        try {
            await fs.remove(entry.file);
            result.removed++;
        } catch (e) {
            fail(e);
        }
    };
    for (const root of roots) await removeAll(root);
    return result;
}

/** Whether any root has an entry; a root that cannot be read counts as empty. */
export async function anyInTrash<F>(fs: TrashFs<F>, roots: readonly F[]): Promise<boolean> {
    for (const root of roots) {
        try {
            if (await fs.hasAny(root)) return true;
        } catch {
            // Not there (an unused trash has no `files` directory yet), or unreadable.
        }
    }
    return false;
}

/**
 * The trash's full/empty state, refreshed on every change the monitor
 * reports. Checks can overlap (a burst of changes); only the newest one's
 * answer is kept, and `onChange` runs only when the state flips.
 */
export class TrashState {
    readonly #onChange: (full: boolean) => void;
    #full = false;
    #generation = 0;
    #stopped = false;

    constructor(onChange: (full: boolean) => void) {
        this.#onChange = onChange;
    }

    get full(): boolean {
        return this.#full;
    }

    async refresh(check: () => Promise<boolean>): Promise<void> {
        if (this.#stopped) return;
        const generation = ++this.#generation;
        let full: boolean;
        try {
            full = await check();
        } catch {
            full = false;
        }
        if (this.#stopped || generation !== this.#generation || full === this.#full) return;
        this.#full = full;
        this.#onChange(full);
    }

    /** No more changes are reported, even from checks still running. */
    stop(): void {
        this.#stopped = true;
    }
}
