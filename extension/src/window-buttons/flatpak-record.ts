/**
 * What we added to the Flatpak global override, and how much of it is
 * confirmed.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * A record is saved before the overrides write; what that write adds is
 * kept in its `pending` part, apart from what earlier applies confirmed,
 * until the write is known to have happened. A pending part is checked
 * against the file, never trusted; the confirmed facts stay as they were.
 */

export const GROUP = 'Context';
export const KEY = 'filesystems';

/** Things we added to the overrides file. */
export interface FlatpakFacts {
    /** The exact entries we added, e.g. `xdg-config/gtk-4.0:ro`. */
    added: string[];
    createdFile: boolean;
    createdGroup: boolean;
    createdKey: boolean;
    /** Directories apply created for the file (deepest first); remove deletes them if empty. */
    createdDirs: string[];
}

export interface FlatpakRecord extends FlatpakFacts {
    /**
     * Only what the last overrides write would add, saved before that write
     * and not yet confirmed: the write may never have happened. Apply checks
     * these entries against the file again; remove takes out only those that
     * are there, and deletes no key, group or file it lists. The facts
     * outside it are confirmed and kept as they are.
     */
    pending?: FlatpakFacts;
}

export const NO_FACTS: Readonly<FlatpakFacts> = Object.freeze({
    added: [], createdFile: false, createdGroup: false, createdKey: false, createdDirs: [],
});

/** One list of dirs, each once, in the order first seen. */
export const uniqueDirs = (...lists: readonly string[][]): string[] => [...new Set(lists.flat())];

/** `base` with `adds` taken as confirmed too (no pending part). */
export function mergeFacts(base: FlatpakFacts, adds: FlatpakFacts): FlatpakRecord {
    return {
        added: [...base.added, ...adds.added],
        createdFile: base.createdFile || adds.createdFile,
        createdGroup: base.createdGroup || adds.createdGroup,
        createdKey: base.createdKey || adds.createdKey,
        createdDirs: uniqueDirs(base.createdDirs, adds.createdDirs),
    };
}

/** The confirmed facts alone, without a pending part. */
export function confirmedFacts(record: FlatpakRecord): FlatpakRecord {
    return mergeFacts(record, NO_FACTS);
}

/** Every dir the record lists, confirmed or pending. */
export function allDirs(record: FlatpakRecord): string[] {
    return uniqueDirs(record.createdDirs, record.pending?.createdDirs ?? []);
}

/**
 * Indexes of one occurrence of each entry of `added` in `items`, skipping
 * `taken`. Items are compared exactly, as GKeyFile reads them (and as
 * Flatpak matches them): ours are written exactly, so a spaced variant is
 * the user's.
 */
export function oursIn(items: readonly string[], added: readonly string[], taken: ReadonlySet<number> = new Set()): Set<number> {
    const gone = new Set<number>();
    for (const entry of added) {
        const i = items.findIndex((item, j) => !taken.has(j) && !gone.has(j) && item === entry);
        if (i >= 0) gone.add(i);
    }
    return gone;
}

function isEmpty(r: FlatpakFacts): boolean {
    return r.added.length === 0 && r.createdDirs.length === 0 && !r.createdFile && !r.createdGroup && !r.createdKey;
}

/**
 * A pending record checked against the file's list (`null`: no file, group
 * or key). The confirmed facts stay as they are, even entries the user has
 * since taken out. Of the pending part, only the entries in the list
 * become ours. The key, group and file it would create cannot be confirmed
 * (the user may have made them), so they are not claimed; its dirs are
 * kept (remove deletes them only while empty). A record without a pending
 * part is returned as it is. `null` when nothing is left.
 */
export function confirmPending(list: readonly string[] | null, record: FlatpakRecord): FlatpakRecord | null {
    const pending = record.pending;
    if (!pending) return record;
    const items = list ?? [];
    // The confirmed entries hold their own occurrences; a pending one needs another.
    const present = oursIn(items, pending.added, oursIn(items, record.added));
    const added = [...present].map(i => items[i]);
    const confirmed = mergeFacts(confirmedFacts(record), {...NO_FACTS, added, createdDirs: pending.createdDirs});
    return isEmpty(confirmed) ? null : confirmed;
}
