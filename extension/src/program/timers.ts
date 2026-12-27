/**
 * The host's timers on the main loop (the `Timers` port of the session and
 * the supervisor): the hello and pong deadlines, the ping interval and the
 * restart waits.
 *
 * They run at `TIMER_PRIORITY`, below the reads of the program's stdout
 * (`READ_PRIORITY`, pipe-reader.ts), so a deadline cannot fire while a
 * read the main loop could do is waiting. GLib dispatches only the
 * highest-priority sources that are ready: when the loop was starved or
 * stalled past a deadline (frames running over their interval, busy
 * default-priority work, a synchronous stall), the pipe that holds the
 * program's `pong` or `hello` is read first and the timer finds the answer
 * already in. A starved loop delays the verdict; it never falsifies it.
 * (At `PRIORITY_DEFAULT` the expired timer ran first, and a healthy
 * program was killed as hung, then fell back for the login.)
 *
 * What stays: the reader starts reads at least `READ_GAP_MS` apart, so an
 * answer written in the last few milliseconds before its deadline may be
 * read after it. That is the deadline's resolution, not starvation. The
 * ping and the restart waits may be late too, which does no harm.
 */

import GLib from 'gi://GLib';

import type {LogOnce} from './log-once.js';
import type {Timers} from './types.js';

/**
 * Below the reads (see the file comment): `PRIORITY_LOW` (300), where
 * `READ_PRIORITY` is `PRIORITY_DEFAULT_IDLE` (200). A larger number is a
 * lower priority.
 */
export const TIMER_PRIORITY = GLib.PRIORITY_LOW;

/** Timers on the main loop; `clear()` removes any still pending. Every callback is isolated. */
export function mainLoopTimers(log: LogOnce): Timers & {clear(): void} {
    const pending = new Set<number>();
    return {
        now: () => GLib.get_monotonic_time() / 1000,
        later: (ms, run) => {
            const id = GLib.timeout_add(TIMER_PRIORITY, Math.max(1, Math.ceil(ms)), () => {
                pending.delete(id);
                try {
                    run();
                } catch (e) {
                    log.once('failed:timer', () => `a timer failed: ${e}`);
                }
                return GLib.SOURCE_REMOVE;
            });
            pending.add(id);
            return () => {
                if (pending.delete(id)) GLib.source_remove(id);
            };
        },
        clear: () => {
            for (const id of pending) GLib.source_remove(id);
            pending.clear();
        },
    };
}
