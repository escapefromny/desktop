// The dock host's deadlines (the hello's and the pong's) against a real
// child over real pipes, with the shared reader and main-loop timers
// (build/program/, build/dock/), while the main loop is stalled or loaded:
// a starved loop may make the verdict late rather than wrong. A child that
// is really hung, or says nothing, is still found out.
//
// One case per run, named by the first argument; run via `just test-dock-reader`.

import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
import System from 'system';

import {
    after, child, finishRun, frames, HELLO_TIMEOUT_MS, hostSession, MUTE, now, PONG_TIMEOUT_MS, PONGER, READ_PRIORITY,
    spin, TIMER_PRIORITY, within,
} from './dock-reader-env.js';
import {check, finish} from './window-buttons-harness.js';

const PING_MS = 2000;

/**
 * Runs `script` as the program for `endMs`, `load(h, t0)` making the main
 * loop busy, then `verify(h)`.
 */
function deadlineCase(script, endMs, load, verify) {
    within(endMs + 5000, (done, loop) => {
        const c = new Gio.Cancellable();
        const proc = child(script);
        const marks = {};
        const t0 = now();
        const h = hostSession(proc, c, {pingMs: PING_MS, onPing: () => load.ping?.(marks, t0)});
        load.start?.(marks, t0);
        after(Math.max(1, endMs - (now() - t0)), () => {
            print(`# ready at ${h.readyAt?.toFixed(0)} ms, verdict at ${h.verdictAt?.toFixed(0)} ms: ${JSON.stringify(h.session.verdict)}; `
                + `pongs read ${h.pongsRead}; marks ${JSON.stringify(marks)}`);
            for (const l of h.logs) print(`#   log: ${l}`);
            verify(h, marks);
            h.stop();
            finishRun(proc, c, loop);
            done();
        });
    });
}

/** A healthy program under the load: no verdict, still running, answered. */
const alive = (h, what) => {
    check(h.session.verdict === null && h.kills === 0, `${what}: no verdict (${JSON.stringify(h.session.verdict)})`);
    check(h.session.ready, `${what}: the program is running`);
};

const since = t0 => now() - t0;

const CASES = {
    stall: () => deadlineCase(PONGER, 14_000, {
        ping: (marks, t0) => {
            if (marks.stallFrom !== undefined) return;
            marks.stallFrom = since(t0);
            GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
                spin(PONG_TIMEOUT_MS + 500);
                marks.stallTo = since(t0);
                return GLib.SOURCE_REMOVE;
            });
        },
    }, (h, marks) => {
        check(marks.stallTo - marks.stallFrom > PONG_TIMEOUT_MS, 'the stall covered the pong deadline');
        alive(h, 'stall');
        check(h.pongsRead >= 1, 'the pong was read');
    }),

    overrun: () => deadlineCase(PONGER, 15_000, {
        start: (marks, t0) => {
            marks.frames = frames(() => {
                const t = since(t0);
                if (t > 1500 && t < 14_000) spin(20);
            });
        },
    }, (h, marks) => {
        GLib.source_remove(marks.frames.id);
        check(marks.frames.ticks > 200, `the frames ran meanwhile (${marks.frames.ticks})`);
        alive(h, 'overrun');
    }),

    busy: () => deadlineCase(PONGER, 15_000, {
        start: (marks, t0) => {
            after(1500, () => GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
                spin(2);
                marks.busyTo = since(t0);
                return since(t0) < 14_000 ? GLib.SOURCE_CONTINUE : GLib.SOURCE_REMOVE;
            }));
        },
    }, (h, marks) => {
        check(marks.busyTo >= 14_000, 'the loop was busy to 14 s');
        alive(h, 'busy');
    }),

    'hello-stall': () => deadlineCase(PONGER, 12_000, {
        start: marks => {
            spin(HELLO_TIMEOUT_MS + 500);
            marks.stalled = true;
        },
    }, h => alive(h, 'hello-stall')),

    hung: () => deadlineCase(MUTE, 13_500, {}, h => {
        check(TIMER_PRIORITY > READ_PRIORITY, 'the host timers run below its reads');
        check(h.readyAt !== null && h.session.verdict?.kind === 'death'
            && h.session.verdict.reason === `it did not answer ping 1 within ${PONG_TIMEOUT_MS / 1000} s: it is hung`,
        `a mute program is hung: ${JSON.stringify(h.session.verdict)}`);
        const due = PING_MS + PONG_TIMEOUT_MS;
        check(h.verdictAt >= due && h.verdictAt < due + 1000, `at the deadline (${h.verdictAt?.toFixed(0)} ms, due ${due})`);
    }),
    silent: () => deadlineCase('exec cat >/dev/null', 11_500, {}, h => {
        check(h.session.verdict?.kind === 'unfit' && /said nothing within 10 s/.test(h.session.verdict.reason),
            `a silent program is unfit: ${JSON.stringify(h.session.verdict)}`);
        check(h.verdictAt >= HELLO_TIMEOUT_MS && h.verdictAt < HELLO_TIMEOUT_MS + 1000, `at the deadline (${h.verdictAt?.toFixed(0)} ms)`);
    }),
};

const name = ARGV[0];
if (!(name in CASES)) {
    printerr(`usage: dock-deadlines.js ${Object.keys(CASES).join('|')}`);
    System.exit(2);
}
CASES[name]();
System.exit(finish() > 0 ? 1 : 0);
