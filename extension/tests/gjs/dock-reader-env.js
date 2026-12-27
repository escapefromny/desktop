// Children, clocks and the host's real session wiring for dock-reader.js,
// dock-writer.js and dock-deadlines.js. Loading this module starts nothing.
//
// Every child is `sh -c '... exec <cmd>'`, so `force_exit` kills the
// command itself, and every command dies once this process does: a writer
// on SIGPIPE when its stdout's reader is gone, a reader of stdin at its
// end. None sleeps unbounded.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {check} from './window-buttons-harness.js';

const PROG = `file://${GLib.get_current_dir()}/build/program`;
const DOCK = `file://${GLib.get_current_dir()}/build/dock`;
export const {PipeReader, READ_PRIORITY} = await import(`${PROG}/pipe-reader.js`);
export const {PipeWriter} = await import(`${PROG}/pipe-writer.js`);
export const {mainLoopTimers, TIMER_PRIORITY} = await import(`${PROG}/timers.js`);
export const {LogOnce} = await import(`${PROG}/log-once.js`);
export const {LineSplitter} = await import(`${PROG}/lines.js`);
export const {READ_GAP_MS} = await import(`${PROG}/read-pace.js`);
export const {Session} = await import(`${DOCK}/session.js`);
export const {HELLO_TIMEOUT_MS, MAX_LINE_BYTES, PING_INTERVAL_MS, PONG_TIMEOUT_MS} = await import(`${DOCK}/protocol.js`);

const LOG_PREFIX = '[escapefromny] dock process:';

/** Milliseconds on the monotonic clock. */
export const now = () => GLib.get_monotonic_time() / 1000;

/** Holds the main loop for `ms`: a stalled or overloaded shell. */
export function spin(ms) {
    const end = now() + ms;
    while (now() < end) { /* busy */ }
}

/** This process's resident set, MiB. */
export function rss() {
    const status = new TextDecoder().decode(GLib.file_get_contents('/proc/self/status')[1]);
    return Number((/VmRSS:\s+(\d+)/.exec(status) ?? [0, 0])[1]) / 1024;
}

export const HELLO = '{"type":"hello","version":1}';
/** Says hello, then answers every ping, from stdin to its end. */
export const PONGER = 'exec perl -e \'$|=1; print "{\\"type\\":\\"hello\\",\\"version\\":1}\\n"; '
    + 'while (<STDIN>) { print "{\\"type\\":\\"pong\\",\\"id\\":$1}\\n" if /"ping"/ && /"id":(\\d+)/ }\'';
/** Says hello, then reads stdin to its end and answers nothing. */
export const MUTE = `printf '%s\\n' '${HELLO}'; exec cat >/dev/null`;

/** Starts `sh -c script` with its stdin and stdout as pipes. */
export function child(script) {
    return Gio.Subprocess.new(['sh', '-c', script], Gio.SubprocessFlags.STDIN_PIPE | Gio.SubprocessFlags.STDOUT_PIPE);
}

/** Ends the case at once: the child killed, then the loop quit. */
export function finishRun(proc, cancellable, loop) {
    cancellable.cancel();
    proc.force_exit();
    loop.quit();
}

/**
 * The host's `Session` over `proc` as process-shell.ts wires it: the real
 * `PipeReader`, `PipeWriter` and `mainLoopTimers`. The ping interval is
 * shortened to `pingMs` so a pong deadline falls inside the case's bound;
 * every other duration is the shipped one. `onChunk` runs after each chunk
 * is fed (a stand-in for what the shell does with it).
 */
export function hostSession(proc, cancellable, {pingMs = PING_INTERVAL_MS, onPing = () => {}, onChunk = () => {}} = {}) {
    const writer = new PipeWriter(proc.get_stdin_pipe());
    const r = {logs: [], kills: 0, messages: 0, readyAt: null, verdictAt: null, pongsRead: 0, session: null, reader: null};
    const t0 = now();
    const log = new LogOnce(l => r.logs.push(`${((now() - t0) / 1000).toFixed(2)} ${l}`), LOG_PREFIX);
    const real = mainLoopTimers(log);
    const timers = {now: real.now, later: (ms, run) => real.later(ms === PING_INTERVAL_MS ? pingMs : ms, run), clear: real.clear};
    const wire = {
        write: (line, done) => {
            if (new TextDecoder().decode(line).includes('"ping"')) onPing();
            writer.write(line, error => done(!error));
        },
        kill: () => {
            r.kills++;
            r.verdictAt ??= now() - t0;
            proc.force_exit();
        },
        close: () => proc.force_exit(),
    };
    r.session = new Session(wire, timers, {ready: () => {
        r.readyAt = now() - t0;
    }, message: () => r.messages++}, log);
    r.reader = new PipeReader(proc.get_stdout_pipe(), cancellable, {
        output: c => {
            if (new TextDecoder().decode(c.subarray(0, Math.min(c.length, 4096))).includes('"pong"')) r.pongsRead++;
            r.session.feed(c);
            onChunk(c);
        },
        ended: () => r.session.ended(),
    });
    r.reader.start();
    r.stop = () => {
        r.reader.stop();
        writer.stop();
        r.session.close();
        timers.clear();
    };
    return r;
}

/** A priority-50 timer every 16 ms: Clutter's redraw. `work(t)` runs in each tick. */
export function frames(work = () => {}) {
    const f = {ticks: 0, worst: 0, last: now()};
    f.id = GLib.timeout_add(50, 16, () => {
        const t = now();
        f.worst = Math.max(f.worst, t - f.last);
        f.last = t;
        f.ticks++;
        work(t);
        return GLib.SOURCE_CONTINUE;
    });
    return f;
}

/** Runs `run(done)` on its own main loop; past `limitMs` the case fails and ends. */
export function within(limitMs, run) {
    const loop = new GLib.MainLoop(null, false);
    let over = false;
    const guard = GLib.timeout_add(GLib.PRIORITY_HIGH, limitMs, () => {
        over = true;
        check(false, `the case ended within ${limitMs} ms`);
        loop.quit();
        return GLib.SOURCE_REMOVE;
    });
    run(() => {
        if (!over) GLib.source_remove(guard);
        loop.quit();
    }, loop);
    loop.run();
}

/** `ms` from now, at a priority above everything under test, so the case ends on time. */
export const after = (ms, run) => GLib.timeout_add(GLib.PRIORITY_HIGH, ms, () => {
    run();
    return GLib.SOURCE_REMOVE;
});
