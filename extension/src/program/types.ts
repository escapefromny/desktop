/**
 * The ports a program of ours runs on: a clock, its pipes, and how it
 * ended. The shell's are `process-shell.ts` and `timers.ts`; the Node
 * tests bring their own. Pure.
 */

/** A clock in milliseconds and a one-shot timer that returns its cancel. */
export interface Timers {
    now(): number;
    later(ms: number, run: () => void): () => void;
}

/** The program's pipes, as the session uses them. */
export interface Wire {
    /** Writes `line` asynchronously; `done` runs once, after. Never called again before then. */
    write(line: Uint8Array, done: (ok: boolean) => void): void;
    /** Kills the program (SIGKILL, our own subprocess only). Its exit is reported as usual. */
    kill(): void;
    /** Kills it and drops what is in flight: nothing is reported after this (the host stops). */
    close(): void;
}

/** How the program ended: its exit status, or the signal that killed it. */
export interface ExitStatus {
    readonly code: number | null;
    readonly signal: number | null;
}

/** What a run of the program tells the supervisor, from the pipes and the process. */
export interface ProgramSink {
    output(chunk: Uint8Array): void;
    /** Its stdout ended. */
    eof(): void;
    exited(status: ExitStatus): void;
}

export interface Spawner {
    /** Starts the program. Throws, with what failed, if it cannot be started. */
    spawn(sink: ProgramSink): Wire;
}

/** What the two ends say to each other, and how. */
export interface Protocol<P> {
    /** Sent in both `hello`s; the ends must speak the same one. */
    readonly version: number;
    /** A message from the program, or null if it is none. Never throws. */
    decode(message: Record<string, unknown>): P | null;
}
