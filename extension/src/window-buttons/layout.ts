/**
 * The `button-layout` decisions: what to save, what to set, what to restore.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * We save the user's value once, set ours, and on remove restore theirs
 * only if the key still holds ours. A change the user made while we were
 * on always wins.
 */

export const LAYOUT_SCHEMA = 'org.gnome.desktop.wm.preferences';
export const LAYOUT_KEY = 'button-layout';
export const OUR_LAYOUT = 'close,minimize,maximize:';

export interface LayoutRecord {
    /** The value before we first set ours. */
    saved: string;
    /** The value we set. */
    set: string;
    /**
     * Saved before `set` was written and not yet confirmed: the write may
     * never have happened, so the next apply checks the value again.
     */
    pending?: true;
}

export interface LayoutApply {
    /** The record once `write` is done (never pending). */
    record: LayoutRecord;
    /** The value to write, or `null` to leave the key alone. */
    write: string | null;
}

/**
 * Apply: with no record, record the current value and set ours (writing
 * only if it differs). With a record, change nothing: the user's value
 * since then wins over a reconcile. A pending record is checked again:
 * the value still `saved` means our write never happened, so it is made
 * now; any other value (ours, or one the user chose) is left.
 */
export function layoutOnApply(record: LayoutRecord | null, current: string): LayoutApply {
    if (record?.pending) {
        const confirmed = {saved: record.saved, set: record.set};
        const write = current === record.saved && current !== record.set ? record.set : null;
        return {record: confirmed, write};
    }
    if (record) return {record, write: null};
    return {
        record: {saved: current, set: OUR_LAYOUT},
        write: current === OUR_LAYOUT ? null : OUR_LAYOUT,
    };
}

/**
 * Remove: restore the saved value when the key still holds the one we set;
 * otherwise leave it. Returns the value to write, or `null`. The record is
 * dropped either way.
 */
export function layoutOnRemove(record: LayoutRecord | null, current: string): string | null {
    if (!record) return null;
    if (current !== record.set) return null;
    return record.saved === current ? null : record.saved;
}
