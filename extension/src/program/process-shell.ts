/**
 * A program of ours as a process: started as a private Wayland client of
 * the shell (`Meta.WaylandClient.new_subprocess`, so the shell can tell
 * its windows from everyone else's), with its stdin and stdout as pipes;
 * its stderr is its log and goes where the shell's does.
 *
 * Everything is asynchronous on the main loop: reads by `PipeReader`, which
 * yields to the shell's frames and holds one buffer however the program
 * writes (pipe-reader.ts), one line at a time by `PipeWriter`, which never
 * waits for a program that does not read (pipe-writer.ts), and
 * `wait_async` for the exit. `close()` kills the process (only this
 * `Gio.Subprocess`, never anything found by name), cancels what is in
 * flight, and makes every callback that still comes find nothing to do.
 */

import Gio from 'gi://Gio';
import Meta from 'gi://Meta';

import type {LogOnce} from './log-once.js';
import {PipeReader} from './pipe-reader.js';
import {PipeWriter} from './pipe-writer.js';
import type {ExitStatus, ProgramSink, Spawner, Wire} from './types.js';

/** One run of the program. */
export class ProgramProcess implements Wire {
    readonly client: Meta.WaylandClient;
    readonly #process: Gio.Subprocess;
    readonly #writer: PipeWriter;
    readonly #reader: PipeReader;
    readonly #cancellable = new Gio.Cancellable();
    readonly #sink: ProgramSink;
    readonly #log: LogOnce;
    #closed = false;

    /** Starts `argv`. Throws (GLib's error) if it cannot be started. */
    constructor(argv: string[], sink: ProgramSink, log: LogOnce) {
        this.#sink = sink;
        this.#log = log;
        const launcher = new Gio.SubprocessLauncher({
            flags: Gio.SubprocessFlags.STDIN_PIPE | Gio.SubprocessFlags.STDOUT_PIPE,
        });
        try {
            // (The casts: Meta's typings carry a second copy of Gio's.)
            this.client = Meta.WaylandClient.new_subprocess(global.context, launcher as never, argv);
        } finally {
            launcher.close();
        }
        this.#process = this.client.get_subprocess() as unknown as Gio.Subprocess;
        const stdin = this.#process.get_stdin_pipe();
        const stdout = this.#process.get_stdout_pipe();
        if (!stdin || !stdout) {
            this.#process.force_exit();
            throw new Error('it has no pipes');
        }
        try {
            this.#writer = new PipeWriter(stdin);
        } catch (e) {
            this.#process.force_exit();
            throw e;
        }
        this.#reader = new PipeReader(stdout, this.#cancellable, {
            output: chunk => this.#sink.output(chunk),
            ended: error => {
                if (error) this.#log.once('io:read', () => `reading from the program failed: ${error}`);
                this.#sink.eof();
            },
        });
        this.#process.wait_async(null, (_p, result) => this.#waited(result));
        this.#reader.start();
    }

    /** Whether `win` is one of this run's windows. */
    owns(win: Meta.Window): boolean {
        if (this.#closed) return false;
        try {
            return this.client.owns_window(win);
        } catch {
            // An X11 window: never ours.
            return false;
        }
    }

    write(line: Uint8Array, done: (ok: boolean) => void): void {
        if (this.#closed) return;
        this.#writer.write(line, error => {
            if (error) this.#log.once('io:write', () => `writing to the program failed: ${error}`);
            done(!error);
        });
    }

    kill(): void {
        try {
            this.#process.force_exit();
        } catch (e) {
            this.#log.once('io:kill', () => `killing the program failed: ${e}`);
        }
    }

    /** Kills it and drops everything in flight; no callback does anything after this. Idempotent. */
    close(): void {
        if (this.#closed) return;
        this.#closed = true;
        this.#reader.stop();
        this.#writer.stop();
        this.kill();
        this.#cancellable.cancel();
    }

    #waited(result: Gio.AsyncResult): void {
        if (this.#closed) return;
        try {
            this.#process.wait_finish(result);
        } catch (e) {
            this.#log.once('io:wait', () => `waiting for the program failed: ${e}`);
        }
        const status: ExitStatus = this.#process.get_if_exited()
            ? {code: this.#process.get_exit_status(), signal: null}
            : {code: null, signal: this.#process.get_if_signaled() ? this.#process.get_term_sig() : null};
        this.#closed = true;
        this.#reader.stop();
        this.#writer.stop();
        this.#cancellable.cancel();
        this.#sink.exited(status);
    }
}

/** Starts `argv` for the supervisor; `started` hears of each run (for its windows). */
export function programSpawner(argv: string[], log: LogOnce, started: (run: ProgramProcess) => void): Spawner {
    return {
        spawn: sink => {
            const run = new ProgramProcess(argv, sink, log);
            started(run);
            return run;
        },
    };
}
