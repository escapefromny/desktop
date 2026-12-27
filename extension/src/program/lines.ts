/**
 * Splits the program's stdout into lines without ever holding more than
 * the cap of one. The host feeds it the chunks it reads; it must not use
 * `Gio.DataInputStream.read_line_async`, which buffers a line without limit
 *. Pure.
 */

export type Piece =
    /** A whole line without its `\n`: a copy, so the chunk may be reused. */
    | {readonly kind: 'line'; readonly bytes: Uint8Array}
    /** A line longer than the cap, dropped up to its `\n`. */
    | {readonly kind: 'too-long'};

const NEWLINE = 0x0a;

/** The unfinished line's first buffer; it doubles as the line grows, up to the cap. */
const FIRST_CAPACITY = 256;

/**
 * The unfinished line is held in one buffer of at most `max` bytes, however
 * it comes: a part per chunk would cost an object per byte to a program
 * writing a byte at a time.
 */
export class LineSplitter {
    #buffer = new Uint8Array(0);
    #size = 0;
    /** The line being read is already too long: drop it up to its `\n`. */
    #skipping = false;

    constructor(readonly max: number) {}

    /** The bytes of the unfinished line held now (never more than `max`). */
    get held(): number {
        return this.#size;
    }

    /** The bytes the held line's buffer takes (never more than `max`). */
    get capacity(): number {
        return this.#buffer.length;
    }

    /** The lines `chunk` finishes, in order. */
    push(chunk: Uint8Array): Piece[] {
        const out: Piece[] = [];
        let start = 0;
        while (start <= chunk.length) {
            const nl = chunk.indexOf(NEWLINE, start);
            const end = nl === -1 ? chunk.length : nl;
            if (nl !== -1 && this.#size === 0 && !this.#skipping && end - start <= this.max) {
                // A whole line in this chunk: copied straight out, nothing held.
                out.push({kind: 'line', bytes: chunk.slice(start, end)});
                start = nl + 1;
                continue;
            }
            this.#take(chunk.subarray(start, end));
            if (nl === -1) break;
            out.push(this.#finish());
            start = nl + 1;
        }
        return out;
    }

    /** The stream ended: an unfinished last line is dropped. */
    reset(): void {
        this.#buffer = new Uint8Array(0);
        this.#size = 0;
        this.#skipping = false;
    }

    #take(part: Uint8Array): void {
        if (part.length === 0 || this.#skipping) return;
        if (this.#size + part.length > this.max) {
            this.#skipping = true;
            this.#buffer = new Uint8Array(0);
            this.#size = 0;
            return;
        }
        const size = this.#size + part.length;
        if (size > this.#buffer.length) {
            let capacity = Math.max(this.#buffer.length, FIRST_CAPACITY);
            while (capacity < size) capacity *= 2;
            const grown = new Uint8Array(Math.min(capacity, this.max));
            grown.set(this.#buffer.subarray(0, this.#size));
            this.#buffer = grown;
        }
        this.#buffer.set(part, this.#size);
        this.#size = size;
    }

    #finish(): Piece {
        const skipped = this.#skipping;
        const bytes = this.#buffer.slice(0, this.#size);
        this.reset();
        return skipped ? {kind: 'too-long'} : {kind: 'line', bytes};
    }
}
