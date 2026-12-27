/**
 * Trailing-edge debounce over an injectable timer.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * The extension passes a GLib main-loop timer; tests pass a fake clock.
 */

export interface Timer {
    /** Run `callback` once after `ms`; returns a handle for `cancel`. */
    schedule(ms: number, callback: () => void): number;
    cancel(handle: number): void;
}

export class Debouncer {
    readonly #timer: Timer;
    readonly #ms: number;
    readonly #callback: () => void;
    #handle: number | null = null;

    constructor(timer: Timer, ms: number, callback: () => void) {
        this.#timer = timer;
        this.#ms = ms;
        this.#callback = callback;
    }

    /** (Re)start the quiet period; the callback runs once it elapses. */
    trigger(): void {
        this.cancel();
        this.#handle = this.#timer.schedule(this.#ms, () => {
            this.#handle = null;
            this.#callback();
        });
    }

    /** Drop a pending run, if any. */
    cancel(): void {
        if (this.#handle === null) return;
        this.#timer.cancel(this.#handle);
        this.#handle = null;
    }

    get pending(): boolean {
        return this.#handle !== null;
    }
}
