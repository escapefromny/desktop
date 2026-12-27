/**
 * Which running apps the dock shows: an app that is not pinned gets its
 * tile only once it has been running for `RUNNING_SETTLE_MS`. A program
 * that maps a window and closes it at once (Brandon's login: a tile for
 * one frame, the dock re-centring left and back) never shows.
 *
 * - **Pinned apps** pass through at once: their tiles are there anyway,
 *   only the running dot changes, and nothing moves.
 * - **The first look** shows everything running (the dock started, or was
 *   switched on, with these apps already up).
 * - **Shown** apps stay shown while they run (unpinning one keeps it).
 * - An app that stops is forgotten: run again, it settles again.
 * - `wait` is how long until the next pending app settles: the caller looks
 *   again then (none pending: null).
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

export interface Settled {
    /** The running apps to show, in the order given. */
    running: string[];
    /** Milliseconds until the next pending app settles, or null. */
    wait: number | null;
}

export class RunningSettle {
    readonly #settle: number;
    /** When each pending app was first seen running, ms. */
    readonly #first = new Map<string, number>();
    readonly #shown = new Set<string>();
    #looked = false;

    constructor(settleMs: number) {
        this.#settle = Math.max(0, settleMs);
    }

    filter(running: readonly string[], favorites: readonly string[], now: number): Settled {
        const live = new Set(running);
        for (const id of [...this.#first.keys()]) if (!live.has(id)) this.#first.delete(id);
        for (const id of [...this.#shown]) if (!live.has(id)) this.#shown.delete(id);
        const pinned = new Set(favorites);
        const out: string[] = [];
        let wait: number | null = null;
        for (const id of running) {
            if (pinned.has(id) || !this.#looked || this.#shown.has(id)) {
                this.#shown.add(id);
                this.#first.delete(id);
                out.push(id);
                continue;
            }
            const since = this.#first.get(id) ?? now;
            this.#first.set(id, since);
            const left = this.#settle - (now - since);
            if (left <= 0) {
                this.#shown.add(id);
                this.#first.delete(id);
                out.push(id);
            } else {
                wait = wait === null ? left : Math.min(wait, left);
            }
        }
        this.#looked = true;
        return {running: out, wait};
    }
}
