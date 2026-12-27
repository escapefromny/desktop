/**
 * One run of a program, as its host talks to it: JSON objects, one to a
 * line, each with a `type`.
 *
 * Both ends say `hello` with their version first; the host sends the rest
 * once the program's has come and matches. After that a `ping` now and then
 * tells a hung program from an idle one. One line is written at a time, and
 * of the messages waiting only the newest of each type is kept: every
 * message to a program says how things are, not what changed.
 *
 * A session ends when the host kills the program (`verdict` says why:
 * `unfit` for one that does not speak this protocol, which starting again
 * will not help, `death` for one that misbehaves), when it exits, or when
 * the host stops (`close`). Nothing it holds runs after that.
 *
 * Pure: the Node tests drive it with a clock and pipes of their own.
 */

import {LineSplitter} from './lines.js';
import type {LogOnce} from './log-once.js';
import type {ExitStatus, Protocol, Timers, Wire} from './types.js';

/** How long the host waits for the program's `hello`. */
export const HELLO_TIMEOUT_MS = 10_000;
/** How often it pings, with no ping outstanding, and how long it waits for the answer. */
export const PING_INTERVAL_MS = 15_000;
export const PONG_TIMEOUT_MS = 10_000;
/** The longest line a program may write. */
export const MAX_LINE_BYTES = 64 * 1024;
/** Lines that make no sense after which a program is killed. */
export const MAX_REJECTED_LINES = 100;
/**
 * Lines and bytes a second a program may write. More for `FLOOD_SECONDS`
 * running is a loop, and a death: one second over may be what queued up
 * while the shell was busy.
 */
export const MAX_LINES_PER_SECOND = 100;
export const MAX_BYTES_PER_SECOND = 1024 * 1024;
export const FLOOD_SECONDS = 2;

export interface Verdict {
    readonly kind: 'unfit' | 'death';
    readonly reason: string;
}

export interface SessionEvents<P> {
    /** The handshake matched: send how things are now. */
    ready(): void;
    message(m: P): void;
}

/** Counts by the second, and says when too many have gone over the limit. */
class Budget {
    #second = -Infinity;
    #used = 0;
    #over = 0;

    constructor(readonly limit: number) {}

    /** True once it has been over the limit for `FLOOD_SECONDS` running. */
    floods(now: number, amount: number): boolean {
        if (now - this.#second >= 1000) {
            if (this.#used <= this.limit || now - this.#second >= 2000) this.#over = 0;
            this.#second = now;
            this.#used = 0;
        }
        const before = this.#used;
        this.#used += amount;
        if (before <= this.limit && this.#used > this.limit) this.#over++;
        return this.#used > this.limit && this.#over >= FLOOD_SECONDS;
    }
}

const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', {fatal: true});

export class Session<H extends {type: string}, P> {
    readonly #protocol: Protocol<P>;
    readonly #wire: Wire;
    readonly #timers: Timers;
    readonly #events: SessionEvents<P>;
    readonly #log: LogOnce;
    readonly #splitter = new LineSplitter(MAX_LINE_BYTES);
    readonly #lines = new Budget(MAX_LINES_PER_SECOND);
    readonly #bytes = new Budget(MAX_BYTES_PER_SECOND);
    readonly #waiting = new Map<string, object>();
    #phase: 'hello' | 'running' | 'over' = 'hello';
    #verdict: Verdict | null = null;
    #writing = false;
    #rejected = 0;
    #pings = 0;
    #cancel: (() => void) | null = null;
    readonly startedAt: number;

    /** Says `hello` at once and waits for the program's. */
    constructor(protocol: Protocol<P>, wire: Wire, timers: Timers, events: SessionEvents<P>, log: LogOnce) {
        this.#protocol = protocol;
        this.#wire = wire;
        this.#timers = timers;
        this.#events = events;
        this.#log = log;
        this.startedAt = timers.now();
        this.#wait(HELLO_TIMEOUT_MS, () => this.#end('unfit', `it said nothing within ${HELLO_TIMEOUT_MS / 1000} s`));
        this.#queue('hello', {type: 'hello', version: protocol.version});
    }

    get ready(): boolean {
        return this.#phase === 'running';
    }

    /** Sends `m`, in place of one of its type still waiting. False if there is nobody to hear it. */
    send(m: H): boolean {
        if (this.#phase !== 'running') return false;
        this.#queue(m.type, m);
        return true;
    }

    /** The program wrote `chunk`. */
    feed(chunk: Uint8Array): void {
        if (this.#over) return;
        if (this.#bytes.floods(this.#timers.now(), chunk.length)) {
            this.#end('death', 'it writes without end');
            return;
        }
        for (const piece of this.#splitter.push(chunk)) {
            if (this.#lines.floods(this.#timers.now(), 1)) this.#end('death', 'it says too much');
            else this.#heard(piece.kind === 'line' ? this.#parse(piece.bytes) : null);
            if (this.#over) return;
        }
    }

    /** The program exited: why the session ended. */
    exited(status: ExitStatus): Verdict {
        this.close();
        const how = status.signal === null ? `exited with status ${status.code}` : `was killed by signal ${status.signal}`;
        return this.#verdict ??= {kind: 'death', reason: `it ${how}`};
    }

    /** Ends without a verdict: the host stops. */
    close(): void {
        this.#phase = 'over';
        this.#cancel?.();
        this.#cancel = null;
        this.#waiting.clear();
    }

    get #over(): boolean {
        return this.#phase === 'over';
    }

    #end(kind: Verdict['kind'], reason: string): void {
        if (this.#over) return;
        this.#verdict = {kind, reason};
        this.close();
        this.#wire.kill();
    }

    /** One wait at a time: for the hello, to ping, for the pong. */
    #wait(ms: number, run: () => void): void {
        this.#cancel?.();
        this.#cancel = this.#timers.later(ms, () => {
            this.#cancel = null;
            if (!this.#over) run();
        });
    }

    #ping(): void {
        this.#queue('ping', {type: 'ping', id: ++this.#pings});
        this.#wait(PONG_TIMEOUT_MS, () => this.#end('death', `it did not answer within ${PONG_TIMEOUT_MS / 1000} s`));
    }

    #queue(type: string, m: object): void {
        this.#waiting.set(type, m);
        this.#pump();
    }

    #pump(): void {
        if (this.#writing || this.#over) return;
        const next = this.#waiting.entries().next();
        if (next.done) return;
        const [type, message] = next.value;
        this.#waiting.delete(type);
        this.#writing = true;
        this.#wire.write(encoder.encode(`${JSON.stringify(message)}\n`), ok => {
            this.#writing = false;
            // One that cannot hear the ping will not answer it.
            if (ok) this.#pump();
        });
    }

    #parse(bytes: Uint8Array): Record<string, unknown> | null {
        try {
            const m: unknown = JSON.parse(decoder.decode(bytes));
            return typeof m === 'object' && m !== null && !Array.isArray(m) ? m as Record<string, unknown> : null;
        } catch {
            return null;
        }
    }

    #heard(m: Record<string, unknown> | null): void {
        if (this.#phase === 'hello') {
            if (m?.type !== 'hello' || m.version !== this.#protocol.version) {
                this.#end('unfit', `it does not speak version ${this.#protocol.version} of this protocol`);
                return;
            }
            this.#phase = 'running';
            this.#wait(PING_INTERVAL_MS, () => this.#ping());
            this.#events.ready();
            return;
        }
        if (m?.type === 'pong') {
            if (m.id === this.#pings) this.#wait(PING_INTERVAL_MS, () => this.#ping());
            return;
        }
        const message = m && this.#protocol.decode(m);
        if (message) {
            this.#events.message(message);
            return;
        }
        // Not what it said: that may be private.
        this.#log.once('rejected', 'the program said something that makes no sense');
        if (++this.#rejected >= MAX_REJECTED_LINES) this.#end('death', 'it makes no sense');
    }
}
