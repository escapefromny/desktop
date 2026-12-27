/**
 * The host's queue of lines for the program, coalescing (PROTOCOL.md
 * "Queues and back-pressure"). The host writes one line at a time,
 * asynchronously, taking the next when the last write finishes; while the
 * program is not reading, each new message replaces the queued one in its
 * slot and moves to the back, so the queue holds at most one message per
 * slot and the program gets the latest of each in the order they last
 * changed. A byte cap bounds it whatever the slots. Pure: the Gio writes
 * are the host's.
 */

import {encodeHost, type HostMessage} from './protocol-host.js';
import {bytesOf} from './protocol-text.js';
import {MAX_QUEUED_BYTES, type DecodeError} from './protocol.js';

export type PushResult =
    | {readonly kind: 'queued'}
    /** Past the byte cap: the program has not read for a long time; kill it. Nothing was queued. */
    | {readonly kind: 'full'}
    /** The program would reject it, so it was not queued: log it. */
    | {readonly kind: 'refused'; readonly error: DecodeError};

/** What a message supersedes: the queued message of the same slot. */
export function slotOf(m: HostMessage): string {
    switch (m.type) {
    case 'stack': return `stack:${m.page.key}`;
    case 'launched': return `launched:${m.key}`;
    default: return m.type;
    }
}

export class HostQueue {
    /** Lines with their `\n`, by slot, oldest change first (a Map keeps insertion order). */
    #lines = new Map<string, Uint8Array>();
    #bytes = 0;

    constructor(readonly maxBytes = MAX_QUEUED_BYTES) {}

    get length(): number {
        return this.#lines.size;
    }

    /** Bytes queued, `\n`s included. */
    get bytes(): number {
        return this.#bytes;
    }

    push(m: HostMessage): PushResult {
        const encoded = encodeHost(m);
        if (!encoded.ok) return {kind: 'refused', error: encoded.error};
        const line = bytesOf(`${encoded.line}\n`);
        const slot = slotOf(m);
        const old = this.#lines.get(slot)?.length ?? 0;
        if (this.#bytes - old + line.length > this.maxBytes) return {kind: 'full'};
        this.#lines.delete(slot);
        this.#lines.set(slot, line);
        this.#bytes += line.length - old;
        return {kind: 'queued'};
    }

    /** The next line to write, with its `\n`, taken off the queue; null when empty. */
    take(): Uint8Array | null {
        const next = this.#lines.entries().next();
        if (next.done) return null;
        const [slot, line] = next.value;
        this.#lines.delete(slot);
        this.#bytes -= line.length;
        return line;
    }

    clear(): void {
        this.#lines.clear();
        this.#bytes = 0;
    }
}
