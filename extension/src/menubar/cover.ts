/**
 * When the shell's own panel is out of sight: while the bar's window is
 * there to take its place. A bar that goes away may be back in a moment,
 * so the panel waits before it returns: a crash should not flash it. Pure.
 */

import type {Timers} from '../program/types.js';

/** Longer than a restart after the first two deaths takes. */
export const PATIENCE_MS = 1500;

export class Cover {
    #bar = false;
    #covered = false;
    #cancel: (() => void) | null = null;

    /** `set` hears whether the panel is to be hidden, when that changes. */
    constructor(readonly timers: Timers, readonly set: (hidden: boolean) => void) {}

    /** The bar's window is there, or gone. */
    bar(there: boolean): void {
        this.#cancel?.();
        this.#cancel = null;
        if (there || !this.#covered) {
            this.#bar = there;
            this.#apply();
            return;
        }
        this.#cancel = this.timers.later(PATIENCE_MS, () => {
            this.#cancel = null;
            this.#bar = false;
            this.#apply();
        });
    }

    /** The panel is back at once, for good. */
    stop(): void {
        this.#cancel?.();
        this.#cancel = null;
        this.#bar = false;
        this.#apply();
    }

    #apply(): void {
        if (this.#bar === this.#covered) return;
        this.#covered = this.#bar;
        this.set(this.#bar);
    }
}
