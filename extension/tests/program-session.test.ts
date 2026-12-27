import assert from 'node:assert/strict';
import {test} from 'node:test';

import {
    HELLO_TIMEOUT_MS, MAX_BYTES_PER_SECOND, MAX_LINES_PER_SECOND, MAX_REJECTED_LINES, PING_INTERVAL_MS, PONG_TIMEOUT_MS, Session,
} from '../src/program/session.js';
import {FakeTimers, fakeLog, FakeWire, HELLO, line, WORDS} from './program-fakes.js';

type Message = {type: string; n: number};

function start() {
    const timers = new FakeTimers();
    const wire = new FakeWire();
    const {log, lines} = fakeLog();
    const heard: string[] = [];
    const session = new Session<Message, string>(WORDS, wire, timers, {
        ready: () => heard.push('READY'), message: m => heard.push(m),
    }, log);
    return {timers, wire, lines, heard, session};
}

function running() {
    const s = start();
    s.session.feed(HELLO);
    return s;
}

const word = (w: string) => line({type: 'word', word: w});

test('says hello, and nothing else until the program has', () => {
    const {wire, session, heard} = start();
    assert.equal(session.send({type: 'a', n: 1}), false);
    session.feed(HELLO);
    assert.deepEqual(heard, ['READY']);
    assert.equal(session.send({type: 'a', n: 2}), true);
    assert.deepEqual(wire.said, [{type: 'hello', version: 3}, {type: 'a', n: 2}]);
});

test('a program of another version, or that says something else first, is unfit', () => {
    for (const first of [line({type: 'hello', version: 2}), word('x'), new TextEncoder().encode('oops\n')]) {
        const {wire, session, heard} = start();
        session.feed(first);
        assert.ok(wire.killed);
        assert.equal(session.exited({code: null, signal: 9}).kind, 'unfit');
        assert.deepEqual(heard, []);
    }
});

test('a program that never says hello is unfit', () => {
    const {timers, wire, session} = start();
    timers.pass(HELLO_TIMEOUT_MS - 1);
    assert.ok(!wire.killed);
    timers.pass(1);
    assert.ok(wire.killed);
    assert.equal(session.exited({code: null, signal: 9}).kind, 'unfit');
});

test('messages come whole however they are cut up', () => {
    const {session, heard} = running();
    const bytes = [...word('one'), ...word('two')];
    for (const b of bytes) session.feed(new Uint8Array([b]));
    assert.deepEqual(heard, ['READY', 'one', 'two']);
});

test('of what waits only the newest of each type is sent', () => {
    const {wire, session} = running();
    wire.stuck = true;
    session.send({type: 'a', n: 1});
    session.send({type: 'a', n: 2});
    session.send({type: 'b', n: 3});
    session.send({type: 'a', n: 4});
    wire.drain();
    assert.deepEqual(wire.said.slice(1), [{type: 'a', n: 1}, {type: 'a', n: 4}, {type: 'b', n: 3}]);
});

test('a program that answers its pings lives, and one that does not is killed', () => {
    const {timers, wire, session} = running();
    for (let id = 1; id <= 3; id++) {
        timers.pass(PING_INTERVAL_MS);
        assert.deepEqual(wire.said.at(-1), {type: 'ping', id});
        session.feed(line({type: 'pong', id}));
    }
    timers.pass(PING_INTERVAL_MS);
    session.feed(line({type: 'pong', id: 3}));
    timers.pass(PONG_TIMEOUT_MS);
    assert.ok(wire.killed, 'an old answer is none');
    assert.equal(session.exited({code: null, signal: 9}).kind, 'death');
});

test('nonsense is passed over, logged once without what it said, and ends it in the end', () => {
    const {timers, wire, session, heard, lines} = running();
    for (let i = 0; i < MAX_REJECTED_LINES - 1; i++) {
        session.feed(line({type: 'secret', i}));
        timers.pass(50);
    }
    session.feed(word('still here'));
    assert.deepEqual(heard, ['READY', 'still here']);
    assert.equal(lines.length, 1);
    assert.ok(!lines[0].includes('secret'));
    session.feed(new TextEncoder().encode('[]\n'));
    assert.ok(wire.killed);
});

test('a burst is let through, and a program that goes on is killed', () => {
    const {timers, wire, session, heard} = running();
    for (let i = 0; i < MAX_LINES_PER_SECOND * 2; i++) session.feed(word('x'));
    assert.ok(!wire.killed);
    timers.pass(5000);
    session.feed(word('later'));
    assert.equal(heard.at(-1), 'later');
    for (let s = 0; s < 3 && !wire.killed; s++) {
        for (let i = 0; i < MAX_LINES_PER_SECOND * 2; i++) session.feed(word('x'));
        timers.pass(1000);
    }
    assert.ok(wire.killed);
});

test('bytes without end are a death, a line or not', () => {
    const {timers, wire, session} = running();
    for (let s = 0; s < 3; s++) {
        session.feed(new Uint8Array(MAX_BYTES_PER_SECOND + 1).fill(65));
        timers.pass(1000);
    }
    assert.ok(wire.killed);
});

test('after the end nothing runs, is sent or is heard', () => {
    const {timers, wire, session, heard} = running();
    const sent = wire.said.length;
    session.close();
    session.feed(word('late'));
    assert.equal(session.send({type: 'a', n: 1}), false);
    timers.pass(60_000);
    assert.deepEqual(heard, ['READY']);
    assert.equal(wire.said.length, sent);
    assert.equal(timers.waiting, 0);
    assert.match(session.exited({code: 2, signal: null}).reason, /status 2/);
});
