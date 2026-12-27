/**
 * One run of the dock program, as the host talks to it (PROTOCOL.md):
 * the handshake and its timeout, the coalescing write queue with one write
 * in flight, the line splitter on its output, rejected lines counted and
 * logged once per class, and the ping that tells a hung program from an
 * idle one. Implements `SessionLike` for the shared `../program/supervisor.js`.
 *
 * Pure: no `gi://` imports, so the Node unit tests drive it with a fake
 * clock and a fake wire.
 */

import {LineSplitter, type Piece} from '../program/lines.js';
import type {LogOnce} from '../program/log-once.js';
import type {SessionLike} from '../program/supervisor.js';
import {encodeHost, type HostMessage} from './protocol-host.js';
import {decodeProgram, helloFromProgram, type ProgramMessage} from './protocol-program.js';
import {HostQueue} from './protocol-queue.js';
import {bytesOf} from './protocol-text.js';
import {
    excerpt, exitVerdict, FLOOD_SECONDS, MAX_BYTES_PER_SECOND, MAX_COMMANDS_PER_SECOND, MAX_MESSAGES_PER_SECOND, RateBudget,
    SHELL_COMMANDS, type DockSessionEvents, type ExitStatus, type Timers, type Verdict, type Wire,
} from './session-parts.js';
import {
    describeError, HELLO_TIMEOUT_MS, MAX_LINE_BYTES, MAX_QUEUED_BYTES, MAX_REJECTED_LINES,
    PING_INTERVAL_MS, PONG_TIMEOUT_MS, PROTOCOL_VERSION, type DecodeError,
} from './protocol.js';

export type {ExitStatus, Timers, Verdict, Wire} from './session-parts.js';
export type {DockSessionEvents as SessionEvents} from './session-parts.js';
export {FLOOD_SECONDS, MAX_BYTES_PER_SECOND, MAX_COMMANDS_PER_SECOND, MAX_MESSAGES_PER_SECOND} from './session-parts.js';

export class Session implements SessionLike<HostMessage, ProgramMessage> {
    readonly #wire: Wire;
    readonly #timers: Timers;
    readonly #events: DockSessionEvents;
    readonly #log: LogOnce;
    readonly #queue = new HostQueue();
    readonly #lines = new LineSplitter(MAX_LINE_BYTES);
    #phase: 'hello' | 'running' | 'over' = 'hello';
    #verdict: Verdict | null = null;
    #writing = false;
    /** A write failed: the program cannot hear us. The ping finds it out if it lives on. */
    #broken = false;
    #rejected = 0;
    #nextPing = 1;
    #outstanding: number | null = null;
    #cancelHello: (() => void) | null = null;
    #cancelPing: (() => void) | null = null;
    #cancelPong: (() => void) | null = null;
    readonly #budget = new RateBudget(MAX_MESSAGES_PER_SECOND);
    readonly #commands = new RateBudget(MAX_COMMANDS_PER_SECOND);
    readonly #bytes = new RateBudget(MAX_BYTES_PER_SECOND);
    readonly startedAt: number;

    /** Writes the host's `hello` at once and waits for the program's. */
    constructor(wire: Wire, timers: Timers, events: DockSessionEvents, log: LogOnce) {
        this.#wire = wire;
        this.#timers = timers;
        this.#events = events;
        this.#log = log;
        this.startedAt = timers.now();
        this.#cancelHello = timers.later(HELLO_TIMEOUT_MS, () => {
            this.#cancelHello = null;
            this.#end('unfit', `it said nothing within ${HELLO_TIMEOUT_MS / 1000} s (no hello)`);
        });
        const hello = encodeHost({type: 'hello', version: PROTOCOL_VERSION});
        if (!hello.ok) throw new Error(`the host's own hello is refused: ${describeError(hello.error)}`);
        this.#writing = true;
        wire.write(bytesOf(`${hello.line}\n`), ok => this.#written(ok));
    }

    /** The handshake matched and the session has not ended. */
    get ready(): boolean {
        return this.#phase === 'running';
    }

    /** Ended: nothing more is read, written or timed. */
    get #over(): boolean {
        return this.#phase === 'over';
    }

    get verdict(): Verdict | null {
        return this.#verdict;
    }

    /** Bytes waiting to be written (for tests). */
    get queued(): number {
        return this.#queue.bytes;
    }

    /** Queues `m` for the program (`SessionLike.send`). */
    send(m: HostMessage): boolean {
        return this.push(m);
    }

    /**
     * Queues `m` for the program. False when it was not queued: before the
     * handshake (the whole state follows it), after the end, or refused.
     */
    push(m: HostMessage): boolean {
        if (this.#phase !== 'running') return false;
        const result = this.#queue.push(m);
        if (result.kind === 'refused') {
            this.#log.once(`refused:${m.type}`, () => `a ${m.type} was not sent: ${describeError(result.error)}`);
            return false;
        }
        if (result.kind === 'full') {
            this.#end('death', `it has not read for too long (${MAX_QUEUED_BYTES} bytes queued)`);
            return false;
        }
        this.#pump();
        return true;
    }

    /** The program wrote `chunk` on its stdout. */
    feed(chunk: Uint8Array): void {
        if (this.#phase === 'over') return;
        if (this.#bytes.admit(this.#timers.now(), chunk.length) === 'flood') {
            this.#end('death', `it wrote more than ${MAX_BYTES_PER_SECOND} bytes a second in ${FLOOD_SECONDS} seconds in a row`);
            return;
        }
        for (const piece of this.#lines.push(chunk)) {
            this.#piece(piece);
            if (this.#over) return;
        }
    }

    /** Its stdout ended: an unfinished last line is dropped. */
    ended(): void {
        this.#lines.reset();
    }

    /** The program exited: why the session ended. The session is over after this. */
    exited(status: ExitStatus): Verdict {
        this.close();
        if (this.#verdict) return this.#verdict;
        this.#verdict = exitVerdict(status);
        return this.#verdict;
    }

    /** Ends the session without a verdict (the host stops): nothing runs after this. Idempotent. */
    close(): void {
        this.#phase = 'over';
        for (const cancel of [this.#cancelHello, this.#cancelPing, this.#cancelPong]) cancel?.();
        this.#cancelHello = this.#cancelPing = this.#cancelPong = null;
        this.#queue.clear();
        this.#lines.reset();
    }

    #end(kind: Verdict['kind'], reason: string): void {
        if (this.#phase === 'over') return;
        this.#verdict = {kind, reason};
        this.close();
        this.#wire.kill();
    }

    #written(ok: boolean): void {
        this.#writing = false;
        if (this.#phase === 'over') return;
        if (!ok) {
            this.#broken = true;
            this.#log.once('write', 'writing to the program failed; nothing more is sent to it');
            return;
        }
        this.#pump();
    }

    #pump(): void {
        if (this.#phase !== 'running' || this.#writing || this.#broken) return;
        const line = this.#queue.take();
        if (!line) return;
        this.#writing = true;
        this.#wire.write(line, ok => this.#written(ok));
    }

    #piece(piece: Piece): void {
        if (this.#phase === 'hello') {
            this.#first(piece);
            return;
        }
        if (!this.#admit(this.#budget, 'flood', 'messages')) return;
        if (piece.kind === 'too-long') {
            this.#reject({reject: 'too-long', at: null, detail: `longer than ${MAX_LINE_BYTES} bytes`}, null);
            return;
        }
        const decoded = decodeProgram(piece.bytes);
        if (!decoded.ok) {
            this.#reject(decoded.error, piece.bytes);
            return;
        }
        const m = decoded.message;
        if (m.type === 'hello') {
            this.#log.once('late:hello', 'a second hello was ignored');
        } else if (m.type === 'pong') {
            this.#pong(m.id);
        } else if (!SHELL_COMMANDS.has(m.type) || this.#admit(this.#commands, 'flood:commands', 'commands for the shell')) {
            try {
                this.#events.message(m);
            } catch (e) {
                this.#log.once(`failed:${m.type}`, () => `carrying out a ${m.type} failed: ${e}`);
            }
        }
    }

    /** The program's first line: its hello, or the end. */
    #first(piece: Piece): void {
        if (piece.kind === 'too-long') {
            this.#end('unfit', `its first line was longer than ${MAX_LINE_BYTES} bytes, not a hello`);
            return;
        }
        const verdict = helloFromProgram(piece.bytes);
        switch (verdict.kind) {
        case 'mismatch':
            this.#end('unfit', `it speaks protocol version ${verdict.version}, this host ${PROTOCOL_VERSION}`);
            return;
        case 'not-hello':
            this.#end('unfit', `it does not speak the protocol: ${verdict.reason}: ${excerpt(piece.bytes)}`);
            return;
        case 'matches':
            break;
        }
        this.#phase = 'running';
        this.#cancelHello?.();
        this.#cancelHello = null;
        try {
            this.#events.ready();
        } catch (e) {
            this.#log.once('failed:ready', () => `sending the state failed: ${e}`);
        }
        if (this.#phase !== 'running') return;
        this.#schedulePing();
        this.#pump();
    }

    /** Whether one more `what` is within the second's `budget`; a sustained flood ends the session. */
    #admit(budget: RateBudget, kind: string, what: string): boolean {
        const admission = budget.admit(this.#timers.now());
        if (admission === 'admit') return true;
        if (admission === 'flood') {
            this.#end('death', `it sent more than ${budget.limit} ${what} a second in ${FLOOD_SECONDS} seconds in a row`);
        } else {
            this.#log.once(kind, `more than ${budget.limit} ${what} in a second: the rest are dropped`);
        }
        return false;
    }

    #reject(error: DecodeError, bytes: Uint8Array | null): void {
        this.#rejected++;
        this.#log.once(`reject:${error.reject}`, () => `rejected a line: ${describeError(error)}: ${excerpt(bytes)}`);
        if (this.#rejected >= MAX_REJECTED_LINES) this.#end('death', `it sent ${this.#rejected} lines the host rejected`);
    }

    #schedulePing(): void {
        this.#cancelPing = this.#timers.later(PING_INTERVAL_MS, () => {
            this.#cancelPing = null;
            this.#ping();
        });
    }

    #ping(): void {
        if (this.#phase !== 'running') return;
        const id = this.#nextPing;
        this.#nextPing = id >= 0xffffffff ? 1 : id + 1;
        this.#outstanding = id;
        this.#cancelPong = this.#timers.later(PONG_TIMEOUT_MS, () => {
            this.#cancelPong = null;
            this.#end('death', `it did not answer ping ${id} within ${PONG_TIMEOUT_MS / 1000} s: it is hung`);
        });
        this.push({type: 'ping', id});
    }

    #pong(id: number): void {
        if (id !== this.#outstanding) {
            this.#log.once('pong', `a pong for ${id} was ignored (waiting for ${this.#outstanding ?? 'none'})`);
            return;
        }
        this.#outstanding = null;
        this.#cancelPong?.();
        this.#cancelPong = null;
        this.#schedulePing();
    }
}
