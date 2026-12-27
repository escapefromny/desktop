// The host's writes to the program's stdin (build/program/pipe-writer.js)
// over real pipes, to children that read late: every byte arrives as it was
// given and the main loop goes on meanwhile.
//
// One case per run, named by the first argument; run via `just test-dock-reader`.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import System from 'system';

import {after, child, finishRun, frames, now, PipeReader, PipeWriter, rss, within} from './dock-reader-env.js';
import {check, finish} from './window-buttons-harness.js';

/** What a new pipe holds (PROTOCOL.md, Queues and back-pressure). */
const PIPE_BYTES = 64 * 1024;
const NL = 10;

/** `size` bytes that name their own place, so a byte lost, moved or changed shows; the last one ends the line. */
function line(size, seed) {
    const out = new Uint8Array(size);
    for (let i = 0; i < size; i++) out[i] = 97 + ((i + (i >> 8) + seed) % 26);
    out[size - 1] = NL;
    return out;
}

/** Fills `stdin`'s pipe to the last byte, so that nothing of the next write fits in it. */
function fillPipe(stdin) {
    let filled = 0;
    while (stdin.is_writable()) filled += stdin.write_nonblocking(new Uint8Array(4096).fill(NL), null);
    check(filled === PIPE_BYTES, `the pipe is full (${filled} bytes)`);
    return filled;
}

/** What a busy shell does to memory just freed: takes blocks of about `size` bytes and writes on them, and collects. */
function churn(size) {
    const blocks = [];
    for (let i = 0; i < 20; i++) blocks.push(new GLib.Bytes(new Uint8Array(size).fill(35)));
    System.gc();
    return blocks;
}

/** Joins what `proc` writes on its stdout until it ends, then hands it over. */
function collect(proc, cancellable, then) {
    const chunks = [];
    new PipeReader(proc.get_stdout_pipe(), cancellable, {
        output: chunk => chunks.push(chunk),
        ended: () => {
            const all = new Uint8Array(chunks.reduce((n, c) => n + c.length, 0));
            let at = 0;
            for (const c of chunks) {
                all.set(c, at);
                at += c.length;
            }
            then(all);
        },
    }).start();
}

/** Checks `got` against `want`, naming the first wrong byte and how many are wrong. */
function same(got, want, what) {
    let first = -1, wrong = 0;
    for (let i = 0; i < want.length; i++) {
        if (got[i] === want[i]) continue;
        if (first < 0) first = i;
        wrong++;
    }
    check(got.length === want.length && wrong === 0,
        `${what}: ${want.length} bytes as given (${got.length} came, ${wrong} wrong, the first at ${first})`);
}

/** Runs `run(item, next)` for each item in turn, then `done()`. */
function each(items, run, done) {
    const [item, ...rest] = items;
    if (item === undefined) done();
    else run(item, () => each(rest, run, done));
}

const CASES = {
    full: () => within(25_000, done => each([2, 200, 3000, 20_000, PIPE_BYTES, 300_000, 4 * 1024 * 1024], (size, next) => {
        const c = new Gio.Cancellable();
        const proc = child('sleep 0.2; exec cat');
        const stdin = proc.get_stdin_pipe();
        const writer = new PipeWriter(stdin);
        const filled = fillPipe(stdin);
        const want = line(size, 0);
        let calls = 0;
        writer.write(want.slice(), error => {
            calls++;
            check(error === null, `${size}: written (${error})`);
            stdin.close(null);
        });
        let kept = churn(size);
        check(calls === 0, `${size}: the write waits for the pipe`);
        const busy = GLib.timeout_add(GLib.PRIORITY_HIGH, 20, () => {
            kept = churn(size);
            return GLib.SOURCE_CONTINUE;
        });
        collect(proc, c, got => {
            GLib.source_remove(busy);
            check(calls === 1 && kept.length > 0, `${size}: done called once (${calls})`);
            same(got.subarray(filled), want, `${size}`);
            next();
        });
    }, done)),

    order: () => within(25_000, done => {
        const c = new Gio.Cancellable();
        const proc = child('exec perl -e \'$|=1; while (my $n = sysread(STDIN, my $d, 30000)) { print $d; '
            + 'select(undef,undef,undef,0.002) }\'');
        const stdin = proc.get_stdin_pipe();
        const real = stdin.write_nonblocking;
        let tries = 0, refused = 0;
        stdin.write_nonblocking = function (...args) {
            if (++tries % 7 === 0) {
                refused++;
                throw new Gio.IOErrorEnum({code: Gio.IOErrorEnum.WOULD_BLOCK, message: 'no room'});
            }
            return real.apply(this, args);
        };
        const writer = new PipeWriter(stdin);
        const lines = [line(PIPE_BYTES + 1, 0),
            ...Array.from({length: 300}, (_, i) => line([2, 90, 700, 5000, 40_000, 90_000][i % 6] + i, i))];
        const want = new Uint8Array(lines.reduce((n, l) => n + l.length, 0));
        let at = 0;
        for (const l of lines) {
            want.set(l, at);
            at += l.length;
        }
        let failed = 0;
        each(lines, (l, next) => {
            writer.write(l, error => {
                if (error) failed++;
                next();
            });
            churn(l.length);
        }, () => stdin.close(null));
        collect(proc, c, got => {
            check(failed === 0 && refused > 10, `every write succeeded (${failed} did not), ${refused} tries found no room`);
            same(got, want, `${lines.length} lines`);
            done();
        });
    }),

    hung: () => within(15_000, done => {
        const c = new Gio.Cancellable();
        const proc = child('sleep 2; exec cat');
        const stdin = proc.get_stdin_pipe();
        const writer = new PipeWriter(stdin);
        const want = line(300_000, 0);
        const f = frames();
        const t0 = now();
        let doneAt = null;
        const short = line(10, 1);
        writer.write(short, () => writer.write(want.slice(), error => {
            doneAt = now() - t0;
            check(error === null, `written (${error})`);
            stdin.close(null);
        }));
        collect(proc, c, got => {
            GLib.source_remove(f.id);
            check(f.worst < 500 && f.ticks > 60, `the main loop went on (${f.ticks} frames, the worst gap ${f.worst.toFixed(0)} ms)`);
            check(doneAt > 1500, `the write waited for the program (${doneAt?.toFixed(0)} ms)`);
            same(got.subarray(short.length), want, 'the line');
            done();
        });
    }),

    now: () => within(5000, (done, loop) => {
        const proc = child('exec cat');
        const writer = new PipeWriter(proc.get_stdin_pipe());
        const stdout = proc.get_stdout_pipe();
        let calls = 0;
        const send = text => {
            writer.write(new TextEncoder().encode(text), () => calls++);
            return new TextDecoder().decode(stdout.read_bytes(64, null).toArray());
        };
        check(send('ping 1\n') === 'ping 1\n' && calls === 0, 'the line was out before the loop ran, done was not called');
        after(100, () => {
            check(calls === 1, `then done was called once (${calls})`);
            check(send('ping 2\n') === 'ping 2\n', 'the next line too');
            writer.stop();
            after(100, () => {
                check(calls === 1, `a line written whole, then stop(): no callback (${calls - 1})`);
                proc.force_exit();
                loop.quit();
                done();
            });
        });
    }),

    ends: () => within(15_000, (done, loop) => each([
        ['stopped', false, writer => writer.stop(), 0],
        ['stopped, begun in done', true, writer => writer.stop(), 0],
        ['the program killed', false, (_w, proc) => proc.force_exit(), 1],
    ], ([name, inDone, end, calls], next) => {
        const proc = child('exec sleep 10');
        const writer = new PipeWriter(proc.get_stdin_pipe());
        const errors = [];
        let begun = false;
        const begin = () => {
            begun = true;
            writer.write(line(300_000, 0), error => errors.push(error));
        };
        if (inDone) writer.write(line(10, 1), begin);
        else begin();
        after(300, () => {
            check(begun && errors.length === 0, `${name}: the write was waiting, part of it in the pipe`);
            end(writer, proc);
        });
        after(600, () => {
            if (calls === 0) {
                proc.force_exit();
                writer.write(line(10, 0), error => errors.push(error));
            }
        });
        after(1000, () => {
            check(errors.length === calls, `${name}: ${calls} callbacks (${errors.length})`);
            if (calls) check(errors[0]?.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.BROKEN_PIPE), `${name}: its error (${errors[0]})`);
            next();
        });
    }, () => {
        loop.quit();
        done();
    })),

    memory: () => within(25_000, (done, loop) => {
        const c = new Gio.Cancellable();
        const proc = child('exec cat >/dev/null');
        const writer = new PipeWriter(proc.get_stdin_pipe());
        const l = line(256 * 1024, 0);
        const base = rss();
        let peak = base, failed = 0, left = 2000;
        const t0 = now();
        const next = error => {
            if (error) failed++;
            peak = Math.max(peak, rss());
            if (left-- > 0 && peak - base < 300) {
                writer.write(l, next);
                return;
            }
            print(`# rss ${base.toFixed(0)} -> peak ${peak.toFixed(0)} MiB in ${(now() - t0).toFixed(0)} ms`);
            check(failed === 0 && left < 0, `every line was written (${failed} failed, ${left + 1} left)`);
            check(peak - base < 64, `RSS grew ${(peak - base).toFixed(0)} MiB (< 64)`);
            finishRun(proc, c, loop);
            done();
        };
        next(null);
    }),
};

const name = ARGV[0];
if (!(name in CASES)) {
    printerr(`usage: dock-writer.js ${Object.keys(CASES).join('|')}`);
    System.exit(2);
}
CASES[name]();
System.exit(finish() > 0 ? 1 : 0);
