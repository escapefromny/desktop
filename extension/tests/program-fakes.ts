/** A clock, pipes and a log for the tests of `src/program` and `src/menubar`. */

import {LogOnce} from '../src/program/log-once.js';
import type {ProgramSink, Protocol, Spawner, Timers, Wire} from '../src/program/types.js';

export class FakeTimers implements Timers {
    #now = 0;
    #next = 0;
    readonly #waiting = new Map<number, {at: number; run: () => void}>();

    now(): number {
        return this.#now;
    }

    later(ms: number, run: () => void): () => void {
        const id = this.#next++;
        this.#waiting.set(id, {at: this.#now + ms, run});
        return () => void this.#waiting.delete(id);
    }

    get waiting(): number {
        return this.#waiting.size;
    }

    /** Lets `ms` pass, running what falls due, in order. */
    pass(ms: number): void {
        const end = this.#now + ms;
        for (;;) {
            const due = [...this.#waiting].filter(([, w]) => w.at <= end).sort((a, b) => a[1].at - b[1].at)[0];
            if (!due) break;
            this.#waiting.delete(due[0]);
            this.#now = due[1].at;
            due[1].run();
        }
        this.#now = end;
    }
}

export class FakeWire implements Wire {
    /** What the program was sent. */
    readonly said: Record<string, unknown>[] = [];
    killed = false;
    closed = false;
    /** While true a write does not finish. */
    stuck = false;
    #done: ((ok: boolean) => void) | null = null;

    write(line: Uint8Array, done: (ok: boolean) => void): void {
        this.said.push(JSON.parse(new TextDecoder().decode(line)) as Record<string, unknown>);
        if (this.stuck) this.#done = done;
        else done(true);
    }

    /** The write that was stuck finishes. */
    drain(): void {
        this.stuck = false;
        const done = this.#done;
        this.#done = null;
        done?.(true);
    }

    kill(): void {
        this.killed = true;
    }

    close(): void {
        this.closed = true;
    }
}

export class FakeSpawner implements Spawner {
    readonly runs: {wire: FakeWire; sink: ProgramSink}[] = [];
    missing = false;

    spawn(sink: ProgramSink): Wire {
        if (this.missing) throw new Error('no such file');
        const wire = new FakeWire();
        this.runs.push({wire, sink});
        return wire;
    }

    get last(): {wire: FakeWire; sink: ProgramSink} {
        return this.runs[this.runs.length - 1];
    }
}

export const line = (m: unknown) => new TextEncoder().encode(`${JSON.stringify(m)}\n`);

/** A program that says `{type: 'word', word: string}`. */
export const WORDS: Protocol<string> = {
    version: 3,
    decode: m => (m.type === 'word' && typeof m.word === 'string' ? m.word : null),
};

export const HELLO = line({type: 'hello', version: 3});

export function fakeLog(): {log: LogOnce; lines: string[]} {
    const lines: string[] = [];
    return {log: new LogOnce(l => lines.push(l), 'test:'), lines};
}
