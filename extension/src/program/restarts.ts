/**
 * When a program that died is started again, and when the host gives
 * up on it. Pure.
 *
 * Every death is a strike. A program that had run for `STABLE_MS` before
 * it died clears the strikes first, so one that crashes once a day is
 * restarted every time, while one that dies again and again soon after it
 * starts (a crash at start, a hang the ping catches: 25 s each) is given
 * up on at the `MAX_STRIKES`th death, about two minutes at most. Restarts
 * wait a little longer each time, so a crash loop never spins.
 */

/** Deaths in a row, each soon after its start, after which the host gives up. */
export const MAX_STRIKES = 5;
/** A program that ran this long before it died starts with no strikes. */
export const STABLE_MS = 5 * 60_000;
/** The wait before the restart after the 1st, 2nd, 3rd... strike (the last repeats). */
export const RESTART_DELAYS_MS: readonly number[] = [250, 500, 1000, 2000];

export type RestartStep =
    | {readonly kind: 'restart'; readonly delay: number}
    | {readonly kind: 'give-up'; readonly reason: string};

export class RestartPolicy {
    #strikes = 0;

    get strikes(): number {
        return this.#strikes;
    }

    /** A program started at `startedAt` died at `now` (ms): what next. */
    died(now: number, startedAt: number): RestartStep {
        if (now - startedAt >= STABLE_MS) this.#strikes = 0;
        this.#strikes++;
        if (this.#strikes >= MAX_STRIKES) {
            return {kind: 'give-up', reason: `it died ${this.#strikes} times, each within ${STABLE_MS / 60_000} minutes of its start`};
        }
        const delays = RESTART_DELAYS_MS;
        return {kind: 'restart', delay: delays[Math.min(this.#strikes, delays.length) - 1]};
    }
}
