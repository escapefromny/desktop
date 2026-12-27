/**
 * Reads the program's stdout for its session, asynchronously on the main
 * loop, so that a program writing as fast as it can neither stops the
 * shell's frames nor grows its memory.
 *
 * - **Priority.** Each read completes at `READ_PRIORITY`, below Clutter's
 *   redraw (`Clutter.PRIORITY_REDRAW`, 50) and its events (`PRIORITY_DEFAULT`).
 *   A pipe that always has data then yields every frame and every input
 *   event, instead of being dispatched alone on every main-loop iteration
 *   (at `PRIORITY_DEFAULT` a valid flood stopped a redraw-priority timer
 *   for the 25 s until the ping killed the program). It is the priority of
 *   ordinary idle work, so the two share the main loop's spare time and
 *   neither starves the other. The session's deadlines run below it
 *   (timers.ts), so a loop too busy to read is too busy to judge
 *   the program by them. The flood itself is ended by the session's budget
 *   (`session.ts`), in about a second.
 * - **Memory.** One buffer of `READ_BYTES`, reused: each read fills it and
 *   hands on a copy of exactly the bytes read. (`read_bytes_async` gives
 *   each read a block of the full size, held by a `GLib.Bytes` until the
 *   JS garbage collector finalizes its wrapper, which it does late since
 *   that memory is not counted against the JS heap: small writes at a high
 *   rate grew the shell by gigabytes.) What the reader holds is then the
 *   one buffer; the splitter's line is bounded by the splitter's cap.
 * - **Pace.** Reads start at least `READ_GAP_MS` apart (read-pace.ts), so
 *   small writes are read together: at most 250 reads a second, however
 *   the program writes.
 *
 * Never `read_line_async`, which buffers a line without limit.
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {READ_BYTES, readDelay} from './read-pace.js';

/** Below redraws and input (see the file comment). */
export const READ_PRIORITY = GLib.PRIORITY_DEFAULT_IDLE;

export interface ReaderEvents {
    /** Bytes read, a copy the receiver may keep. */
    output(chunk: Uint8Array): void;
    /** The stream ended, or reading failed (`error`). Nothing comes after this. */
    ended(error: unknown): void;
}

/** One read in flight at a time, from `start()` until the end, `stop()` or the cancellable. */
export class PipeReader {
    readonly #stream: Gio.BufferedInputStream;
    readonly #cancellable: Gio.Cancellable;
    readonly #events: ReaderEvents;
    #stopped = false;
    #lastStart = -Infinity;
    #wait = 0;

    constructor(stream: Gio.InputStream, cancellable: Gio.Cancellable, events: ReaderEvents) {
        // The pipe stays the subprocess's to close.
        this.#stream = new Gio.BufferedInputStream({
            base_stream: stream, buffer_size: READ_BYTES, close_base_stream: false,
        });
        this.#cancellable = cancellable;
        this.#events = events;
    }

    start(): void {
        this.#read();
    }

    /** No callback does anything after this; the caller cancels what is in flight. Idempotent. */
    stop(): void {
        this.#stopped = true;
        if (this.#wait) GLib.source_remove(this.#wait);
        this.#wait = 0;
    }

    /** The next read, now or once the gap since the last one has passed. */
    #next(): void {
        const delay = readDelay(this.#lastStart, GLib.get_monotonic_time() / 1000);
        if (delay === 0) {
            this.#read();
            return;
        }
        this.#wait = GLib.timeout_add(READ_PRIORITY, Math.ceil(delay), () => {
            this.#wait = 0;
            if (!this.#stopped) this.#read();
            return GLib.SOURCE_REMOVE;
        });
    }

    #read(): void {
        this.#lastStart = GLib.get_monotonic_time() / 1000;
        // -1: as much as the buffer takes, which is all of it, since each read is consumed whole.
        this.#stream.fill_async(-1, READ_PRIORITY, this.#cancellable, (_s, result) => {
            if (this.#stopped) return;
            let chunk: Uint8Array;
            try {
                if (this.#stream.fill_finish(result) <= 0) {
                    this.#end(null);
                    return;
                }
                // A copy of the bytes in the buffer, then the buffer emptied (no I/O: they are buffered).
                chunk = this.#stream.peek_buffer();
                this.#stream.skip(chunk.length, null);
            } catch (e) {
                this.#end(e);
                return;
            }
            this.#events.output(chunk);
            if (!this.#stopped) this.#next();
        });
    }

    #end(error: unknown): void {
        this.stop();
        this.#events.ended(error);
    }
}
