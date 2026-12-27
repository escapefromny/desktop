/**
 * Keeps a program running: starts it, gives each run a `Session`, starts
 * it again when it dies (`RestartPolicy`) and gives up when it cannot
 * start, does not speak the protocol, or keeps dying. Every run starts
 * from nothing: the host says how things are on `ready`.
 *
 * Callbacks from a run that is no longer the current one (it was
 * replaced, or the supervisor stopped) find nothing: each run's sink is
 * bound to its generation. After `stop()` no event is raised.
 *
 * Pure: the spawner, the clock and the timers are ports.
 */

import type {LogOnce} from './log-once.js';
import {RestartPolicy} from './restarts.js';
import {Session, type SessionEvents, type Verdict} from './session.js';
import type {ExitStatus, ProgramSink, Protocol, Spawner, Timers, Wire} from './types.js';

export interface SessionLike<H, P> {
    readonly startedAt: number;
    readonly ready: boolean;
    send(m: H): boolean;
    feed(chunk: Uint8Array): void;
    ended?(): void;
    exited(status: ExitStatus): Verdict;
    close(): void;
}

export type SessionFactory<H, P> = (
    wire: Wire,
    timers: Timers,
    events: SessionEvents<P>,
    log: LogOnce,
) => SessionLike<H, P>;

export interface SupervisorEvents<P> {
    /** A program matched the handshake: tell it how things are. */
    ready(): void;
    message(m: P): void;
    /** The current program is gone: it died or was killed. */
    gone(): void;
    /** No more programs. Raised at most once. */
    gaveUp(reason: string): void;
}

export class Supervisor<H extends {type: string}, P> {
    readonly #makeSession: SessionFactory<H, P>;
    readonly #spawner: Spawner;
    readonly #timers: Timers;
    readonly #events: SupervisorEvents<P>;
    readonly #log: LogOnce;
    readonly #policy = new RestartPolicy();
    #generation = 0;
    #session: SessionLike<H, P> | null = null;
    #wire: Wire | null = null;
    #cancelRestart: (() => void) | null = null;
    #over = false;

    constructor(
        protocolOrFactory: Protocol<P> | SessionFactory<H, P>,
        spawner: Spawner,
        timers: Timers,
        events: SupervisorEvents<P>,
        log: LogOnce,
    ) {
        this.#makeSession = typeof protocolOrFactory === 'function'
            ? protocolOrFactory
            : (wire, t, ev, l) => new Session<H, P>(protocolOrFactory, wire, t, ev, l);
        this.#spawner = spawner;
        this.#timers = timers;
        this.#events = events;
        this.#log = log;
    }

    /** Starts the first program. */
    start(): void {
        this.#launch();
    }

    /** A program is up and has matched the handshake. */
    get ready(): boolean {
        return this.#session?.ready ?? false;
    }

    /** Sends `m` to the current program; false when there is none ready. */
    send(m: H): boolean {
        return this.#session?.send(m) ?? false;
    }

    /** Stops for good: kills the program (ours), cancels a pending restart. Raises nothing. Idempotent. */
    stop(): void {
        if (this.#over) return;
        this.#over = true;
        this.#generation++;
        this.#cancelRestart?.();
        this.#cancelRestart = null;
        const wire = this.#wire;
        this.#session?.close();
        this.#session = null;
        this.#wire = null;
        wire?.close();
    }

    #launch(): void {
        if (this.#over) return;
        const generation = ++this.#generation;
        const current = () => (generation === this.#generation && !this.#over ? this.#session : null);
        const sink: ProgramSink = {
            output: chunk => current()?.feed(chunk),
            eof: () => current()?.ended?.(),
            exited: status => {
                if (generation === this.#generation && !this.#over) this.#exited(status);
            },
        };
        let wire: Wire;
        try {
            wire = this.#spawner.spawn(sink);
        } catch (e) {
            this.#giveUp(`it could not be started: ${e instanceof Error ? e.message : e}`);
            return;
        }
        this.#wire = wire;
        this.#session = this.#makeSession(wire, this.#timers, {
            ready: () => {
                this.#log.line('the program is running');
                this.#raise(() => this.#events.ready());
            },
            message: m => this.#raise(() => this.#events.message(m)),
        }, this.#log);
    }

    #exited(status: ExitStatus): void {
        const session = this.#session;
        this.#session = null;
        this.#wire = null;
        if (!session) return;
        const verdict = session.exited(status);
        this.#raise(() => this.#events.gone());
        if (this.#over) return;
        if (verdict.kind === 'unfit') {
            this.#giveUp(verdict.reason);
            return;
        }
        const step = this.#policy.died(this.#timers.now(), session.startedAt);
        if (step.kind === 'give-up') {
            this.#giveUp(`${step.reason}; the last time ${verdict.reason}`);
            return;
        }
        this.#log.line(`the program stopped (${verdict.reason}); starting it again in ${step.delay} ms`);
        this.#cancelRestart = this.#timers.later(step.delay, () => {
            this.#cancelRestart = null;
            this.#launch();
        });
    }

    #giveUp(reason: string): void {
        if (this.#over) return;
        this.stop();
        this.#raise(() => this.#events.gaveUp(reason));
    }

    #raise(run: () => void): void {
        try {
            run();
        } catch (e) {
            this.#log.once('failed:event', () => `the host failed to follow the program: ${e}`);
        }
    }
}
