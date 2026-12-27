/**
 * The state record as apply and remove use it: read once, updated as each
 * step runs, and saved before any change outside our own files is made, so
 * a change is never left unrecorded.
 *
 * Pure logic over an injected `Io`: no `gi://` imports, so it runs under
 * the Node unit tests. A record that cannot be read is moved aside to
 * `window-buttons.json.corrupt` (its data kept for the user) and the run
 * starts from an empty record.
 */

import {cloneState, loadState, statePath, storeState, type Io} from './io.js';
import {attempt, note} from './report.js';
import type {State} from './state.js';

export interface Recorder {
    /** The record as it was read (empty when missing or unreadable). */
    readonly prev: State;
    /** The record as this run leaves it. */
    next: State;
    /** The state file's text on disk (`null`: none). */
    text: string | null;
    /** False when an unreadable record could not be moved aside: nothing may be saved over it. */
    readonly usable: boolean;
}

export const CORRUPT_SUFFIX = '.corrupt';

/** Reads the record; an unreadable one is moved aside first (logged). */
export function openRecord(io: Io, errors: string[]): Recorder {
    const loaded = loadState(io);
    let text = loaded.text;
    let usable = true;
    if (loaded.status === 'corrupt') {
        const path = statePath(io);
        const aside = path + CORRUPT_SUFFIX;
        usable = attempt(io, errors, `moving the unreadable state (${loaded.reason}) aside`, () => {
            io.moveFile(path, aside);
        });
        if (usable) {
            note(io, `unreadable state (${loaded.reason}); moved it to ${aside} and starting afresh`);
            text = null;
        }
    }
    return {prev: loaded.state, next: cloneState(loaded.state), text, usable};
}

/**
 * Saves `rec.next` if it changed. Returns whether it is now on disk; a
 * failure is an error in `errors`, and an unusable record is never saved.
 */
export function saveRecord(io: Io, errors: string[], rec: Recorder, what: string): boolean {
    if (!rec.usable) return false;
    return attempt(io, errors, what, () => {
        rec.text = storeState(io, rec.next, rec.text);
    });
}
