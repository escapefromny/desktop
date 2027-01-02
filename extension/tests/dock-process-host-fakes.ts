// Fakes for the dock program host's pure parts: a clock with one-shot
// timers that runs them only when told to, and a wire that records what
// is written and lets each write finish when the test says.

import {LogOnce} from '../src/program/log-once.js';
import type {Timers, Wire} from '../src/program/types.js';

export const LOG_PREFIX = '[escapefromny] dock process:';

export class FakeClock implements Timers {
    t = 0;
    #next = 1;
    readonly #pending = new Map<number, {at: number; run: () => void}>();

    now(): number {
        return this.t;
    }

    later(ms: number, run: () => void): () => void {
        const id = this.#next++;
        this.#pending.set(id, {at: this.t + ms, run});
        return () => {
            this.#pending.delete(id);
        };
    }

    /** Timers waiting to run. */
    get pending(): number {
        return this.#pending.size;
    }

    /** Moves time on by `ms`, running every timer that falls due, in order. */
    advance(ms: number): void {
        const end = this.t + ms;
        for (;;) {
            let first: [number, {at: number; run: () => void}] | null = null;
            for (const entry of this.#pending) if (entry[1].at <= end && (!first || entry[1].at < first[1].at)) first = entry;
            if (!first) break;
            this.#pending.delete(first[0]);
            this.t = first[1].at;
            first[1].run();
        }
        this.t = end;
    }
}

const decoder = new TextDecoder();

export class FakeWire implements Wire {
    /** Every line written, without its `\n`, in order. */
    readonly lines: string[] = [];
    /** Writes not finished yet. */
    readonly #waiting: ((ok: boolean) => void)[] = [];
    kills = 0;
    closes = 0;
    /** Finish every write at once (true), or hold each until `finish()`. */
    auto: boolean;
    inFlight = 0;
    maxInFlight = 0;

    constructor(auto = true) {
        this.auto = auto;
    }

    write(line: Uint8Array, done: (ok: boolean) => void): void {
        const text = decoder.decode(line);
        if (!text.endsWith('\n') || text.indexOf('\n') !== text.length - 1) throw new Error(`not one line: ${text}`);
        this.lines.push(text.slice(0, -1));
        this.inFlight++;
        this.maxInFlight = Math.max(this.maxInFlight, this.inFlight);
        const finish = (ok: boolean) => {
            this.inFlight--;
            done(ok);
        };
        if (this.auto) finish(true);
        else this.#waiting.push(finish);
    }

    /** Finishes the oldest held write. */
    finish(ok = true): void {
        const next = this.#waiting.shift();
        if (!next) throw new Error('no write in flight');
        next(ok);
    }

    get held(): number {
        return this.#waiting.length;
    }

    kill(): void {
        this.kills++;
    }

    close(): void {
        this.closes++;
    }

    /** The messages written, parsed. */
    messages(): {type: string; [key: string]: unknown}[] {
        return this.lines.map(l => JSON.parse(l));
    }

    types(): string[] {
        return this.messages().map(m => m.type);
    }
}

export function recordingLog(): {log: LogOnce; lines: string[]} {
    const lines: string[] = [];
    return {log: new LogOnce(l => lines.push(l), LOG_PREFIX), lines};
}

export const bytes = (text: string) => new TextEncoder().encode(text);
export const HELLO = '{"type":"hello","version":6}\n';
