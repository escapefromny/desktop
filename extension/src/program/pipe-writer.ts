/**
 * Writes the session's lines to the program's stdin on the main loop,
 * whenever the pipe has room, so that a program that does not read neither
 * stops the shell nor gets a wrong byte.
 *
 * - **Memory.** Never `write_all_async` or `write_async` with a
 *   `Uint8Array`. GIO does not copy the buffer and reads it again whenever
 *   the pipe has room, but what GJS gives it is a temporary copy of the
 *   array, freed as soon as the call returns: what did not fit at once is
 *   written from freed memory. Keeping the array alive does not help,
 *   since the array is not what GIO reads. Here each write is a
 *   synchronous call that never waits, so the copy outlives it. (A
 *   `GLib.Bytes` is safe too, but its memory stays until the JS garbage
 *   collector finalizes its wrapper, as for reads (pipe-reader.ts): lines
 *   at 50 MB a second grew the process by half a gigabyte.)
 * - **Blocking.** `Gio.Subprocess` leaves its end of the pipe blocking, and
 *   GIO's asynchronous writes then only wait for *some* room: a write of
 *   more than fits holds the main loop until the program has read the
 *   rest, for ever if it is hung. So the pipe is made non-blocking here
 *   (this end only: the program's own is another file description).
 */

import Gio from 'gi://Gio';
import type GioUnix from 'gi://GioUnix';
import GLib from 'gi://GLib';
import GLibUnix from 'gi://GLibUnix';

/** Bytes offered in one write, copied by GJS each time: what an empty pipe takes. */
const WRITE_BYTES = 64 * 1024;

/** One line in flight at a time, each until its `done` or `stop()`. */
export class PipeWriter {
    readonly #stream: GioUnix.OutputStream;
    #stopped = false;
    #source = 0;

    /** Throws (GLib's error) if the pipe cannot be made non-blocking. The pipe stays the subprocess's to close. */
    constructor(stream: Gio.OutputStream) {
        this.#stream = stream as unknown as GioUnix.OutputStream;
        GLibUnix.set_fd_nonblocking(this.#stream.get_fd(), true);
    }

    /**
     * Writes all of `line`, what fits at once (a ping is out before
     * anything can stall the loop, whatever its deadline then sees), then
     * calls `done` once, always from the main loop: with null, or with the
     * error that stopped it. Until then it is not called again and `line`
     * is not changed.
     */
    write(line: Uint8Array, done: (error: unknown) => void): void {
        if (this.#stopped) return;
        let at = 0;
        let error: unknown = null;
        /** Writes what the pipe takes now; whether that was the end of it. */
        const step = (): boolean => {
            try {
                at += this.#stream.write_nonblocking(line.subarray(at, at + WRITE_BYTES), null);
            } catch (e) {
                if (e instanceof GLib.Error && e.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.WOULD_BLOCK)) return false;
                error = e;
                return true;
            }
            return at >= line.length;
        };
        const end = (): boolean => {
            // Before `done`, which may write the next line.
            this.#source = 0;
            done(error);
            return GLib.SOURCE_REMOVE;
        };
        // Ready when there is room, and when the program closed its end (the write then says so).
        this.#source = step()
            ? GLib.idle_add(GLib.PRIORITY_DEFAULT, end)
            : GLibUnix.fd_add_full(GLib.PRIORITY_DEFAULT, this.#stream.get_fd(), GLib.IOCondition.OUT,
                () => (step() ? end() : GLib.SOURCE_CONTINUE));
    }

    /** Drops what is in flight; no callback comes after this. Idempotent. */
    stop(): void {
        this.#stopped = true;
        if (this.#source) GLib.source_remove(this.#source);
        this.#source = 0;
    }
}
