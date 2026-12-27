import assert from 'node:assert/strict';
import {test} from 'node:test';

import {MAX_STRIKES, RESTART_DELAYS_MS, STABLE_MS} from '../src/program/restarts.js';
import {type SessionFactory, Supervisor} from '../src/program/supervisor.js';
import {FakeSpawner, FakeTimers, fakeLog, HELLO, line, WORDS} from './program-fakes.js';

function start(missing = false) {
    const timers = new FakeTimers();
    const spawner = new FakeSpawner();
    spawner.missing = missing;
    const heard: string[] = [];
    const s = new Supervisor<{type: string}, string>(WORDS, spawner, timers, {
        ready: () => heard.push('ready'), message: m => heard.push(m), gone: () => heard.push('gone'),
        gaveUp: () => heard.push('gave up'),
    }, fakeLog().log);
    s.start();
    const die = () => spawner.last.sink.exited({code: 1, signal: null});
    return {timers, spawner, heard, s, die};
}

test('a program that dies is started again, and hears everything again', () => {
    const {timers, spawner, heard, s, die} = start();
    assert.equal(s.send({type: 'a'}), false);
    spawner.last.sink.output(HELLO);
    assert.ok(s.ready && s.send({type: 'a'}));
    die();
    assert.equal(s.send({type: 'a'}), false);
    assert.equal(spawner.runs.length, 1);
    timers.pass(RESTART_DELAYS_MS[0]);
    assert.equal(spawner.runs.length, 2);
    spawner.last.sink.output(HELLO);
    assert.deepEqual(heard, ['ready', 'gone', 'ready']);
});

test('one that keeps dying is given up on, one that dies now and then is not', () => {
    const {timers, spawner, heard, die} = start();
    const live = () => {
        spawner.last.sink.output(HELLO);
        const run = spawner.last;
        // Answers its pings for long enough to count.
        for (let ms = 0; ms < STABLE_MS; ms += 1000) {
            timers.pass(1000);
            const ping = run.wire.said.at(-1);
            if (ping?.type === 'ping') run.sink.output(line({type: 'pong', id: ping.id}));
        }
    };
    for (let i = 0; i < 20; i++) {
        live();
        die();
        timers.pass(10_000);
    }
    assert.ok(!heard.includes('gave up'));
    live();
    for (let i = 0; i < MAX_STRIKES; i++) {
        die();
        timers.pass(5000);
    }
    assert.equal(heard.at(-1), 'gave up');
    const runs = spawner.runs.length;
    timers.pass(60_000);
    assert.equal(spawner.runs.length, runs);
});

test('one that is missing or does not fit is given up on at once', () => {
    assert.deepEqual(start(true).heard, ['gave up']);
    const {timers, spawner, heard} = start();
    spawner.last.sink.output(line({type: 'hello', version: 9}));
    spawner.last.sink.exited({code: null, signal: 9});
    timers.pass(60_000);
    assert.deepEqual(heard, ['gone', 'gave up']);
    assert.equal(spawner.runs.length, 1);
});

test('stopping kills it, and nothing is raised or started after', () => {
    const {timers, spawner, heard, s, die} = start();
    spawner.last.sink.output(HELLO);
    s.stop();
    s.stop();
    assert.ok(spawner.last.wire.closed);
    spawner.last.sink.output(line({type: 'word', word: 'late'}));
    die();
    timers.pass(60_000);
    assert.deepEqual(heard, ['ready']);
    assert.equal(spawner.runs.length, 1);
});

test('stopping while it waits to start again starts nothing', () => {
    const {timers, spawner, s, die} = start();
    die();
    s.stop();
    timers.pass(60_000);
    assert.equal(spawner.runs.length, 1);
    assert.equal(timers.waiting, 0);
});

test('a custom session factory receives eof via ended() and controls verdicts', () => {
    const timers = new FakeTimers();
    const spawner = new FakeSpawner();
    const events: string[] = [];
    const factory: SessionFactory<{type: string}, string> = (_wire, t, ev) => ({
        startedAt: t.now(),
        ready: true,
        send: m => (events.push(`send:${m.type}`), true),
        feed: () => events.push('feed'),
        ended: () => events.push('eof'),
        exited: () => ({kind: 'unfit', reason: 'bad protocol'}),
        close: () => events.push('close'),
    });
    const s = new Supervisor(factory, spawner, timers, {
        ready: () => events.push('ready'),
        message: m => events.push(`msg:${m}`),
        gone: () => events.push('gone'),
        gaveUp: r => events.push(`gaveUp:${r}`),
    }, fakeLog().log);
    s.start();
    assert.equal(s.send({type: 'hello'}), true);
    spawner.last.sink.eof();
    spawner.last.sink.exited({code: 3, signal: null});
    assert.deepEqual(events, ['send:hello', 'eof', 'gone', 'gaveUp:bad protocol']);
});

test('a throwing ready or message handler is isolated and does not stall output', () => {
    const timers = new FakeTimers();
    const spawner = new FakeSpawner();
    const {log, lines} = fakeLog();
    const heard: string[] = [];
    const s = new Supervisor<{type: string}, string>(WORDS, spawner, timers, {
        ready: () => {
            heard.push('ready');
            throw new Error('boom ready');
        },
        message: m => {
            heard.push(m);
            if (m === 'bad') throw new Error('boom msg');
        },
        gone: () => heard.push('gone'),
        gaveUp: () => heard.push('gave up'),
    }, log);
    s.start();
    assert.doesNotThrow(() => spawner.last.sink.output(HELLO));
    assert.doesNotThrow(() => spawner.last.sink.output(line({type: 'word', word: 'bad'})));
    assert.doesNotThrow(() => spawner.last.sink.output(line({type: 'word', word: 'after'})));
    assert.deepEqual(heard, ['ready', 'bad', 'after']);
    assert.ok(lines.some(l => l.includes('the host failed to follow the program')));
});
