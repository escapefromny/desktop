/**
 * Which of a folder's files a stack shows, and in what order (DK-41).
 *
 * - Hidden files (a leading `.` or `standard::is-hidden`) and backup files
 *   (`standard::is-backup`) are left out.
 * - Name: the display name through a name comparison (case-insensitive,
 *   numeric-aware, locale collation: `file2` before `file10`).
 * - Date Modified: `time::modified`. Date Created: `time::created`, or
 *   `time::modified` where the file system records no birth time.
 * - Kind: the content type's description, as Finder's Kind column.
 * - Ascending is A to Z / oldest first, Descending Z to A / newest first.
 * - Ties: by name ascending, then by the raw name (code units), whatever
 *   the order, so the result is total and the same on every read. Sorting
 *   by Name in Descending reverses the whole name comparison, raw name
 *   included, so it is exactly Ascending reversed.
 * - Folders are sorted among the files, as macOS stacks do.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * The shell layer turns each `Gio.FileInfo` into a `StackFileInfo`.
 */

import type {SortField, SortOrder} from './keys.js';

/** One file in a stacked folder, as plain data. Symlinks carry their target's facts. */
export interface StackFileInfo {
    /** The file's own name in the folder (`standard::name`), as a string. */
    name: string;
    /** What the user sees (`standard::display-name`). */
    displayName: string;
    /** `time::modified`, in any unit as long as all items use the same one. */
    modified: number;
    /** `time::created` in the same unit, or null where the file system has no birth time. */
    created: number | null;
    /** The content type's description (`Gio.content_type_get_description`). */
    kind: string;
    /** `standard::is-hidden`. */
    hidden: boolean;
    /** `standard::is-backup`. */
    backup: boolean;
    /** A folder (sorted among the files all the same). */
    directory: boolean;
}

/** Compares two display names; negative when `a` sorts first. */
export type NameCompare = (a: string, b: string) => number;

/**
 * A comparison that needs nothing from the platform: case-insensitive
 * (`toLowerCase`), runs of digits compared by value, everything else by
 * code unit. Used when `Intl.Collator` is unavailable.
 */
export function plainNameCompare(a: string, b: string): number {
    const runs = (s: string) => s.toLowerCase().match(/\d+|\D+/g) ?? [];
    const x = runs(a);
    const y = runs(b);
    for (let i = 0; i < Math.min(x.length, y.length); i++) {
        const p = x[i];
        const q = y[i];
        if (p === q) continue;
        const pd = /^\d/.test(p);
        const qd = /^\d/.test(q);
        if (pd && qd) {
            const pv = p.replace(/^0+/, '');
            const qv = q.replace(/^0+/, '');
            if (pv.length !== qv.length) return pv.length - qv.length;
            if (pv !== qv) return pv < qv ? -1 : 1;
            continue;
        }
        return p < q ? -1 : 1;
    }
    return x.length - y.length;
}

let collator: NameCompare | null = null;

/**
 * Locale collation, case- and accent-insensitive, numeric-aware
 * (`Intl.Collator(undefined, {numeric: true, sensitivity: 'base'})`),
 * made on first use; `plainNameCompare` if the runtime has no working
 * `Intl.Collator`.
 */
export function defaultNameCompare(a: string, b: string): number {
    if (collator === null) collator = makeCollator();
    return collator(a, b);
}

function makeCollator(): NameCompare {
    try {
        const c = new Intl.Collator(undefined, {numeric: true, sensitivity: 'base'});
        if (c.compare('file2', 'file10') < 0 && c.compare('a', 'A') === 0) return c.compare;
    } catch {
        // No Intl in this runtime: fall through.
    }
    return plainNameCompare;
}

/** Whether a stack shows the file (not hidden, not a backup). */
export function isShown(item: StackFileInfo): boolean {
    return !item.hidden && !item.backup && !item.name.startsWith('.');
}

/**
 * The value a date sort uses for `item`. A date that is not a finite
 * number counts as missing: a creation time falls back to the
 * modification time, a modification time reads as 0, so the order stays
 * total.
 */
export function dateOf(item: StackFileInfo, field: 'date-modified' | 'date-created'): number {
    const modified = Number.isFinite(item.modified) ? item.modified : 0;
    if (field === 'date-modified') return modified;
    return item.created !== null && Number.isFinite(item.created) ? item.created : modified;
}

const rawCompare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

/** The comparison for `field` and `order`, ties included (see the module comment). */
export function stackComparator(field: SortField, order: SortOrder,
    compareNames: NameCompare = defaultNameCompare): (a: StackFileInfo, b: StackFileInfo) => number {
    const sign = order === 'descending' ? -1 : 1;
    const byName = (a: StackFileInfo, b: StackFileInfo) =>
        compareNames(a.displayName, b.displayName) || rawCompare(a.name, b.name);
    switch (field) {
    case 'name':
        return (a, b) => sign * byName(a, b);
    case 'kind':
        return (a, b) => sign * compareNames(a.kind, b.kind) || byName(a, b);
    case 'date-modified':
    case 'date-created':
        return (a, b) => sign * Math.sign(dateOf(a, field) - dateOf(b, field)) || byName(a, b);
    }
}

/** The shown files of a folder, sorted. A new array; `items` is not changed. */
export function arrangeStack<T extends StackFileInfo>(items: readonly T[], field: SortField, order: SortOrder,
    compareNames: NameCompare = defaultNameCompare): T[] {
    return items.filter(isShown).sort(stackComparator(field, order, compareNames));
}

/** The first `n` items (fewer when there are fewer; none for n <= 0). */
export function takeFirst<T>(items: readonly T[], n: number): T[] {
    return items.slice(0, Math.max(0, Math.floor(n)));
}
