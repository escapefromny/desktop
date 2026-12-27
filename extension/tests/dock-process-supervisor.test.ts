// Keeping the dock program running: the restart policy, and the
// supervisor through start, handshake, deaths, restarts, giving up and
// stopping in every state, with stale callbacks from old runs ignored.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {MAX_STRIKES, RESTART_DELAYS_MS, RestartPolicy, STABLE_MS} from '../src/program/restarts.js';
import {Supervisor} from '../src/program/supervisor.js';
import type {ProgramSink} from '../src/program/types.js';
import type {HostMessage} from '../src/dock/protocol-host.js';
import type {ProgramMessage} from '../src/dock/protocol-program.js';
import {HELLO_TIMEOUT_MS, PING_INTERVAL_MS, PONG_TIMEOUT_MS} from '../src/dock/protocol.js';
import {Session} from '../src/dock/session.js';
import {bytes, FakeClock, FakeWire, HELLO, recordingLog} from './dock-process-host-fakes.js';

const dockSession = (wire: Parameters<typeof Session extends new (...a: infer A) => unknown ? (...a: A) => void : never>[0],
    timers: Parameters<typeof Session extends new (...a: infer A) => unknown ? (...a: A) => void : never>[1],
    events: Parameters<typeof Session extends new (...a: infer A) => unknown ? (...a: A) => void : never>[2],
    log: Parameters<typeof Session extends new (...a: infer A) => unknown ? (...a: A) => void : never>[3]) =>
    new Session(wire, timers, events, log);

describe('dock host: the restart policy', () => {
    test('restarts with growing waits, and gives up at the 5th death in a row', () => {
        const p = new RestartPolicy();
        const steps = [];
        for (let i = 0; i < MAX_STRIKES; i++) steps.push(p.died(i * 1000 + 500, i * 1000));
        assert.deepEqual(steps.slice(0, -1), RESTART_DELAYS_MS.map(delay => ({kind: 'restart', delay})));
        assert.equal(steps.at(-1)!.kind, 'give-up');
        assert.equal(MAX_STRIKES, 5);
    });

    test('a program that ran 5 minutes starts again with no strikes', () => {
        const p = new RestartPolicy();
        for (let i = 0; i < MAX_STRIKES - 1; i++) p.died(10, 0);
        assert.equal(p.strikes, MAX_STRIKES - 1);
        assert.deepEqual(p.died(STABLE_MS, 0), {kind: 'restart', delay: RESTART_DELAYS_MS[0]});
        assert.equal(p.strikes, 1);
        assert.equal(p.died(STABLE_MS - 1 + 100, 100).kind, 'restart', 'one ms short of stable still counts');
        assert.equal(p.strikes, 2);
    });

    test('a death 11 s after its start still counts (the spike\'s 10 s rule let it loop for ever)', () => {
        const p = new RestartPolicy();
        let step;
        for (let i = 0; i < MAX_STRIKES; i++) step = p.died(11_000, 0);
        assert.equal(step!.kind, 'give-up');
    });

    test('a hung program (25 s a run) is given up on in about two minutes', () => {
        const p = new RestartPolicy();
        let t = 0;
        let step;
        do {
            const start = t;
            t += PING_INTERVAL_MS + PONG_TIMEOUT_MS;
            step = p.died(t, start);
            if (step.kind === 'restart') t += step.delay;
        } while (step.kind === 'restart');
        assert.ok(t < 3 * 60_000, `${t} ms`);
    });
});

interface Run {
    sink: ProgramSink;
    wire: FakeWire;
}

function setup(failSpawn: () => Error | null = () => null) {
    const clock = new FakeClock();
    const {log, lines} = recordingLog();
    const runs: Run[] = [];
    const events = {ready: 0, gone: 0, gaveUp: [] as string[], messages: [] as ProgramMessage[]};
    let supervisor: Supervisor<HostMessage, ProgramMessage>;
    const spawner = {
        spawn: (sink: ProgramSink) => {
            const err = failSpawn();
            if (err) throw err;
            const wire = new FakeWire();
            runs.push({sink, wire});
            return wire;
        },
    };
    supervisor = new Supervisor<HostMessage, ProgramMessage>(dockSession, spawner, clock, {
        ready: () => {
            events.ready++;
            supervisor.send({type: 'close'});
        },
        message: m => events.messages.push(m),
        gone: () => events.gone++,
        gaveUp: reason => events.gaveUp.push(reason),
    }, log);
    return {clock, lines, runs, events, supervisor};
}

const last = (runs: Run[]) => runs[runs.length - 1];

describe('dock host: the supervisor', () => {
    test('starts one program, sends the state on its hello, passes its messages on', () => {
        const {runs, events, supervisor} = setup();
        supervisor.start();
        assert.equal(runs.length, 1);
        assert.equal(supervisor.ready, false);
        assert.equal(supervisor.send({type: 'close'}), false, 'nothing before the hello');
        runs[0].sink.output(bytes(`${HELLO}{"type":"click","key":"a"}\n`));
        assert.equal(supervisor.ready, true);
        assert.equal(events.ready, 1);
        assert.deepEqual(runs[0].wire.types(), ['hello', 'close']);
        assert.deepEqual(events.messages, [{type: 'click', key: 'a'}]);
    });

    test('logs one line each time a program matches the handshake, none before', () => {
        const {runs, supervisor, clock, lines} = setup();
        supervisor.start();
        const running = () => lines.filter(l => l.endsWith('the program is running')).length;
        assert.equal(running(), 0);
        runs[0].sink.output(bytes(HELLO));
        assert.equal(running(), 1);
        runs[0].sink.output(bytes(HELLO));
        assert.equal(running(), 1, 'a second hello is not a second start');
        runs[0].sink.exited({code: 1, signal: null});
        clock.advance(RESTART_DELAYS_MS[0]);
        assert.equal(running(), 1, 'a restarted program is not running until its hello');
        runs[1].sink.output(bytes(HELLO));
        assert.equal(running(), 2);
    });

    test('a program that cannot be started: give up at once, no restart', () => {
        const {runs, events, supervisor, clock} = setup(() => new Error('No such file or directory'));
        supervisor.start();
        assert.equal(runs.length, 0);
        assert.equal(events.gaveUp.length, 1);
        assert.match(events.gaveUp[0], /could not be started: No such file/);
        clock.advance(60_000);
        assert.equal(events.gaveUp.length, 1);
        assert.equal(clock.pending, 0);
    });

    test('a death restarts it after the policy\'s wait; the new run gets a new handshake', () => {
        const {runs, events, supervisor, clock, lines} = setup();
        supervisor.start();
        runs[0].sink.output(bytes(HELLO));
        runs[0].sink.exited({code: null, signal: 11});
        assert.equal(events.gone, 1);
        assert.equal(supervisor.ready, false);
        assert.ok(lines.some(l => l.includes('killed by signal 11') && l.includes('250 ms')));
        clock.advance(RESTART_DELAYS_MS[0] - 1);
        assert.equal(runs.length, 1);
        clock.advance(1);
        assert.equal(runs.length, 2);
        assert.deepEqual(runs[1].wire.types(), ['hello']);
        runs[1].sink.output(bytes(HELLO));
        assert.equal(events.ready, 2);
    });

    test('keeps dying: given up at the 5th death in a row, once', () => {
        const {runs, events, supervisor, clock} = setup();
        supervisor.start();
        for (let i = 0; i < MAX_STRIKES; i++) {
            last(runs).sink.output(bytes(HELLO));
            last(runs).sink.exited({code: 1, signal: null});
            clock.advance(10_000);
        }
        assert.equal(runs.length, MAX_STRIKES);
        assert.equal(events.gaveUp.length, 1);
        assert.match(events.gaveUp[0], /died 5 times.*status 1/);
        assert.equal(clock.pending, 0);
    });

    test('a program that does not speak the protocol: give up at once, no restart', () => {
        for (const run of [
            (r: Run) => r.sink.output(bytes('{"type":"hello","version":2}\n')),
            (r: Run) => r.sink.output(bytes('hello\n')),
            (r: Run) => r.sink.exited({code: 3, signal: null}),
        ]) {
            const {runs, events, supervisor, clock} = setup();
            supervisor.start();
            run(runs[0]);
            if (runs[0].wire.kills) runs[0].sink.exited({code: null, signal: 9});
            assert.equal(events.gaveUp.length, 1);
            clock.advance(60_000);
            assert.equal(runs.length, 1, 'never restarted');
        }
    });

    test('no hello in 10 s: killed; its exit gives up', () => {
        const {runs, events, supervisor, clock} = setup();
        supervisor.start();
        clock.advance(HELLO_TIMEOUT_MS);
        assert.equal(runs[0].wire.kills, 1);
        assert.equal(events.gaveUp.length, 0, 'waits for the exit');
        runs[0].sink.exited({code: null, signal: 9});
        assert.match(events.gaveUp[0], /no hello/);
    });

    test('hung: killed by the ping, restarted as a death', () => {
        const {runs, events, supervisor, clock} = setup();
        supervisor.start();
        runs[0].sink.output(bytes(HELLO));
        clock.advance(PING_INTERVAL_MS + PONG_TIMEOUT_MS);
        assert.equal(runs[0].wire.kills, 1);
        runs[0].sink.exited({code: null, signal: 9});
        assert.equal(events.gaveUp.length, 0);
        clock.advance(RESTART_DELAYS_MS[0]);
        assert.equal(runs.length, 2);
    });

    test('callbacks from an old run are ignored', () => {
        const {runs, events, supervisor, clock} = setup();
        supervisor.start();
        runs[0].sink.output(bytes(HELLO));
        runs[0].sink.exited({code: 1, signal: null});
        clock.advance(RESTART_DELAYS_MS[0]);
        runs[0].sink.output(bytes('{"type":"click","key":"old"}\n'));
        runs[0].sink.eof();
        runs[0].sink.exited({code: 1, signal: null});
        assert.deepEqual(events.messages, []);
        assert.equal(events.gone, 1);
        assert.equal(runs.length, 2);
        // The old run's line never reached the new run's session, which still waits for its hello.
        assert.equal(runs[1].wire.kills, 0);
        assert.deepEqual(events.gaveUp, []);
        assert.equal(supervisor.ready, false);
        runs[1].sink.output(bytes(HELLO));
        assert.equal(supervisor.ready, true, 'the new run matches its handshake');
        assert.equal(events.ready, 2);
    });

    describe('stop, in every state', () => {
        const states: [string, (s: ReturnType<typeof setup>) => void][] = [
            ['before the hello', () => {}],
            ['running', s => s.runs[0].sink.output(bytes(HELLO))],
            ['waiting for a ping\'s answer', s => {
                s.runs[0].sink.output(bytes(HELLO));
                s.clock.advance(PING_INTERVAL_MS);
            }],
            ['waiting to restart', s => {
                s.runs[0].sink.output(bytes(HELLO));
                s.runs[0].sink.exited({code: 1, signal: null});
            }],
            ['killed, its exit not yet in', s => s.clock.advance(HELLO_TIMEOUT_MS)],
            ['given up', s => s.runs[0].sink.exited({code: 3, signal: null})],
        ];
        for (const [name, reach] of states) {
            test(name, () => {
                const s = setup();
                s.supervisor.start();
                reach(s);
                const before = {...s.events, gaveUp: [...s.events.gaveUp]};
                const wire = s.runs[0].wire;
                const closes = wire.closes;
                s.supervisor.stop();
                s.supervisor.stop();
                assert.equal(s.clock.pending, 0, 'no timer left');
                assert.equal(s.supervisor.ready, false);
                assert.equal(s.supervisor.send({type: 'close'}), false);
                for (const run of s.runs) {
                    run.sink.output(bytes(`${HELLO}{"type":"click","key":"a"}\n`));
                    run.sink.exited({code: 1, signal: null});
                }
                s.clock.advance(10 * 60_000);
                assert.equal(s.runs.length, 1, 'nothing started');
                assert.equal(s.events.ready, before.ready, 'no event after stop');
                assert.equal(s.events.gone, before.gone);
                assert.deepEqual(s.events.gaveUp, before.gaveUp);
                const live = name === 'before the hello' || name === 'running' || name.startsWith('waiting for')
                    || name.startsWith('killed');
                assert.equal(wire.closes, closes + (live ? 1 : 0), 'a live program is closed, once');
            });
        }
    });

    test('an event handler that throws is logged and the supervisor goes on', () => {
        const clock = new FakeClock();
        const {log, lines} = recordingLog();
        const runs: Run[] = [];
        const supervisor = new Supervisor<HostMessage, ProgramMessage>(dockSession, {spawn: sink => {
            const wire = new FakeWire();
            runs.push({sink, wire});
            return wire;
        }}, clock, {ready: () => {}, message: () => {}, gone: () => {
            throw new Error('gone failed');
        }, gaveUp: () => {}}, log);
        supervisor.start();
        runs[0].sink.exited({code: 1, signal: null});
        assert.ok(lines.some(l => l.includes('gone failed')));
        clock.advance(RESTART_DELAYS_MS[0]);
        assert.equal(runs.length, 2);
    });
});
