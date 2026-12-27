// The host's reader of the program's stdout (build/program/pipe-reader.js)
// over real pipes, with sh, perl and yes children: frames keep their rate
// under a flood, memory and reads stay bounded under small writes, every
// byte and line arrives exactly across chunks, and nothing is called after
// stop(). The deadlines under a loaded main loop are dock-deadlines.js.
//
// One case per run, named by the first argument; run via `just test-dock-reader`.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import System from 'system';

import {
    after, child, finishRun, frames, hostSession, HELLO, LineSplitter, MAX_LINE_BYTES, now, PipeReader, PipeWriter,
    READ_PRIORITY, rss, spin, within,
} from './dock-reader-env.js';
import {check, finish} from './window-buttons-harness.js';

const READ_BYTES = 64 * 1024;

/** A `yes` flood of valid lines into the host's session, `chunkMs` of work after each chunk, against the redraw. */
function floodFrames(chunkMs) {
    within(10_000, (done, loop) => {
        check(READ_PRIORITY > 50 && READ_PRIORITY > GLib.PRIORITY_DEFAULT, 'reads complete below redraws and input');
        const c = new Gio.Cancellable();
        const proc = child(`printf '%s\\n' '${HELLO}'; exec yes '{"type":"ask-menu","key":"app:a"}'`);
        const h = hostSession(proc, c, {onChunk: () => spin(chunkMs)});
        const f = frames();
        const t0 = now();
        after(2500, () => {
            const elapsed = now() - t0;
            f.worst = Math.max(f.worst, now() - f.last);
            const expected = elapsed / 16;
            print(`# ticks ${f.ticks} of ${expected.toFixed(0)}, worst gap ${f.worst.toFixed(0)} ms, verdict at ${h.verdictAt?.toFixed(0)} ms`);
            check(f.ticks >= 0.9 * expected, `the redraw kept ${f.ticks} of ${expected.toFixed(0)} ticks (>= 90 %)`);
            check(f.worst < 100, `no redraw waited ${f.worst.toFixed(0)} ms (< 100)`);
            check(h.session.verdict?.kind === 'death' && /messages a second in 2 seconds in a row/.test(h.session.verdict.reason),
                `the flood is a death: ${JSON.stringify(h.session.verdict)}`);
            check(h.verdictAt !== null && h.verdictAt <= 2000, `within 2 s (${h.verdictAt?.toFixed(0)} ms)`);
            GLib.source_remove(f.id);
            h.stop();
            finishRun(proc, c, loop);
            done();
        });
    });
}

const CASES = {
    frames: () => floodFrames(0),
    'frames-busy': () => floodFrames(5),

    memory: () => within(12_000, (done, loop) => {
        const c = new Gio.Cancellable();
        const proc = child('exec perl -e \'$|=1; while (1) { syswrite(STDOUT, "{\\"type\\":\\"show-apps\\"}\\n") or exit; '
            + 'select(undef,undef,undef,0.00002) }\'');
        const lines = new LineSplitter(MAX_LINE_BYTES);
        let reads = 0, count = 0, ended = 0;
        const reader = new PipeReader(proc.get_stdout_pipe(), c, {
            output: chunk => {
                reads++;
                count += lines.push(chunk).length;
            },
            ended: () => ended++,
        });
        const base = rss();
        let peak = base;
        const t0 = now();
        const end = () => {
            const secs = (now() - t0) / 1000;
            print(`# rss ${base.toFixed(0)} -> peak ${peak.toFixed(0)} MiB, ${(reads / secs).toFixed(0)} reads/s, ${count} lines`);
            check(peak - base < 32, `RSS grew ${(peak - base).toFixed(0)} MiB (< 32)`);
            check(reads / secs <= 260, `${(reads / secs).toFixed(0)} reads a second (<= 260)`);
            check(count / secs >= 1000 && ended === 0, `it read the writer: ${(count / secs).toFixed(0)} lines a second`);
            reader.stop();
            finishRun(proc, c, loop);
            done();
        };
        let finished = false;
        GLib.timeout_add(GLib.PRIORITY_HIGH, 100, () => {
            if (finished) return GLib.SOURCE_REMOVE;
            peak = Math.max(peak, rss());
            if (peak - base > 300 || now() - t0 >= 4000) {
                finished = true;
                end();
                return GLib.SOURCE_REMOVE;
            }
            return GLib.SOURCE_CONTINUE;
        });
        reader.start();
    }),

    bytes: () => within(20_000, (done, loop) => {
        let seed = 7;
        const random = () => {
            seed = (seed + 0x6D2B79F5) | 0;
            let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
            t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
            return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
        };
        const MAX = 1000;
        const lengths = [0, MAX - 1, MAX, MAX + 1, 1, READ_BYTES + 5];
        for (let i = 0; i < 3000; i++) lengths.push(Math.floor(random() * 1600));
        const text = lengths.map((n, i) => String.fromCharCode(97 + (i % 26)).repeat(n)).join('\n') + '\n' + 'z'.repeat(50);
        const data = new TextEncoder().encode(text);
        const c = new Gio.Cancellable();
        const proc = child('exec perl -e \'$/=undef; my $d=<STDIN>; srand(7); my $i=0; while ($i < length $d) { '
            + 'my $w = syswrite(STDOUT, $d, 1 + int(rand(9000)), $i); exit 1 unless defined $w; $i += $w; '
            + 'select(undef,undef,undef,rand(0.002)) }\'');
        const splitter = new LineSplitter(MAX);
        const chunks = [], pieces = [];
        let ended = 0, afterEnd = 0, endError = 'none', biggest = 0;
        const reader = new PipeReader(proc.get_stdout_pipe(), c, {
            output: chunk => {
                if (ended) afterEnd++;
                chunks.push(chunk);
                biggest = Math.max(biggest, chunk.length);
                pieces.push(...splitter.push(chunk));
            },
            ended: error => {
                ended++;
                endError = error;
                splitter.reset();
                after(300, () => {
                    const joined = new Uint8Array(chunks.reduce((n, ch) => n + ch.length, 0));
                    let at = 0;
                    for (const ch of chunks) {
                        joined.set(ch, at);
                        at += ch.length;
                    }
                    check(joined.length === data.length && joined.every((b, i) => b === data[i]),
                        `the ${chunks.length} chunks join to exactly the ${data.length} bytes written`);
                    check(chunks.length > 10 && biggest <= READ_BYTES, `many chunks, none over ${READ_BYTES} bytes (${biggest})`);
                    const want = lengths.map((n, i) => (n > MAX ? null : n === 0 ? '' : String.fromCharCode(97 + (i % 26)).repeat(n)));
                    const got = pieces.map(p => (p.kind === 'too-long' ? null : new TextDecoder().decode(p.bytes)));
                    check(got.length === want.length && got.every((g, i) => g === want[i]),
                        `${want.length} lines exact, in order, too long ones as such (${got.length} came)`);
                    check(ended === 1 && endError === null && afterEnd === 0 && splitter.held === 0,
                        'one end, no error, nothing after it, the unfinished line dropped');
                    finishRun(proc, c, loop);
                    done();
                });
            },
        });
        reader.start();
        const stdin = proc.get_stdin_pipe();
        new PipeWriter(stdin).write(data, error => {
            check(!error, `the bytes were all written (${error})`);
            stdin.close(null);
        });
    }),

    stop: () => within(15_000, (done, loop) => {
        const writer = ms => `exec perl -e '$|=1; while (1) { syswrite(STDOUT, ("x" x 99) . "\\n") or exit; select(undef,undef,undef,${ms}) }'`;
        const run = ([name, how, ms], next) => {
            const c = new Gio.Cancellable();
            const proc = child(writer(ms));
            let outputs = 0, stoppedAt = null, late = 0;
            const stop = () => {
                reader.stop();
                if (how !== 'in flight, not cancelled') c.cancel();
                stoppedAt = outputs;
            };
            const reader = new PipeReader(proc.get_stdout_pipe(), c, {
                output: () => {
                    if (stoppedAt !== null) late++;
                    outputs++;
                    if (how === 'inside' && outputs === 50) stop();
                },
                ended: () => {
                    if (stoppedAt !== null) late++;
                },
            });
            reader.start();
            if (how !== 'inside') after(how === 'timer' ? 300 : 700, stop);
            after(1600, () => {
                check(stoppedAt !== null && stoppedAt >= (ms < 0.01 ? 10 : 2), `${name}: it read (${stoppedAt} outputs) and stopped`);
                check(late === 0, `${name}: no callback after stop() (${late})`);
                c.cancel();
                proc.force_exit();
                next();
            });
        };
        const runs = [
            ['inside an output', 'inside', 0.001],
            ['from a timer', 'timer', 0.001],
            ['a read in flight, cancelled', 'in flight', 0.3],
            ['a read in flight, not cancelled', 'in flight, not cancelled', 0.3],
        ];
        const next = () => {
            const r = runs.shift();
            if (r) {
                run(r, next);
            } else {
                loop.quit();
                done();
            }
        };
        next();
    }),
};

const name = ARGV[0];
if (!(name in CASES)) {
    printerr(`usage: dock-reader.js ${Object.keys(CASES).join('|')}`);
    System.exit(2);
}
CASES[name]();
System.exit(finish() > 0 ? 1 : 0);
