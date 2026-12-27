/**
 * How apply and remove report what happened: every failure becomes a
 * logged error in the outcome instead of a throw.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

import type {Io} from './io.js';

export interface Outcome {
    /** One message per step that failed; empty when everything worked. */
    errors: string[];
}

const PREFIX = '[escapefromny] window buttons:';

/** Runs `step`; a throw becomes a logged error. Returns whether it worked. */
export function attempt(io: Io, errors: string[], what: string, step: () => void): boolean {
    try {
        step();
        return true;
    } catch (e) {
        const message = `${what}: ${e instanceof Error ? e.message : String(e)}`;
        errors.push(message);
        io.log(`${PREFIX} ${message}`);
        return false;
    }
}

export function note(io: Io, message: string): void {
    io.log(`${PREFIX} ${message}`);
}
