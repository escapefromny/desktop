// One run of the dock program as the host talks to it: the ping that tells
// a hung program from an idle one, the exit, and that nothing runs once the
// session is over.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {
    HELLO_TIMEOUT_MS, MAX_REJECTED_LINES, PING_INTERVAL_MS, PONG_TIMEOUT_MS,
} from '../src/dock/protocol.js';
import {bytes, HELLO} from './dock-process-host-fakes.js';
import {setup} from './dock-process-session-setup.js';

describe('dock host session: the ping', () => {
    test('every 15 s with none outstanding; a pong in time keeps it alive', () => {
        const {session, wire, clock} = setup();
        session.feed(bytes(HELLO));
        clock.advance(PING_INTERVAL_MS - 1);
        assert.ok(!wire.types().includes('ping'));
        clock.advance(1);
        assert.deepEqual(wire.messages().at(-1), {type: 'ping', id: 1});
        clock.advance(PONG_TIMEOUT_MS - 1);
        session.feed(bytes('{"type":"pong","id":1}\n'));
        clock.advance(PONG_TIMEOUT_MS * 2);
        assert.equal(session.verdict, null);
        clock.advance(PING_INTERVAL_MS);
        assert.deepEqual(wire.messages().filter(m => m.type === 'ping').map(m => m.id), [1, 2]);
    });

    test('no second ping while one is outstanding', () => {
        const {session, wire, clock} = setup();
        session.feed(bytes(HELLO));
        clock.advance(PING_INTERVAL_MS + PONG_TIMEOUT_MS - 1);
        assert.equal(wire.types().filter(t => t === 'ping').length, 1);
    });

    test('no matching pong 10 s after the ping: hung, killed as a death', () => {
        const {session, wire, clock, lines} = setup();
        session.feed(bytes(HELLO));
        clock.advance(PING_INTERVAL_MS);
        session.feed(bytes('{"type":"pong","id":7}\n'));
        assert.equal(lines.filter(l => l.includes('pong for 7')).length, 1);
        clock.advance(PONG_TIMEOUT_MS);
        assert.equal(session.verdict?.kind, 'death');
        assert.match(session.verdict!.reason, /hung/);
        assert.equal(wire.kills, 1);
        assert.equal(clock.pending, 0, 'no timer left');
    });

    test('a stalled pipe: the ping is queued behind the write in flight and still times out', () => {
        const {session, wire, clock} = setup(false);
        wire.finish();
        session.feed(bytes(HELLO));
        clock.advance(PING_INTERVAL_MS + PONG_TIMEOUT_MS);
        assert.equal(session.verdict?.kind, 'death');
    });
});

describe('dock host session: the end', () => {
    for (const [status, kind, reason] of [
        [{code: 3, signal: null}, 'unfit', /status 3/],
        [{code: 0, signal: null}, 'death', /status 0/],
        [{code: 101, signal: null}, 'death', /status 101/],
        [{code: null, signal: 11}, 'death', /signal 11/],
        [{code: null, signal: null}, 'death', /exited/],
    ] as const) {
        test(`an exit with ${JSON.stringify(status)} is a ${kind}`, () => {
            const {session} = setup();
            session.feed(bytes(HELLO));
            const v = session.exited(status);
            assert.equal(v.kind, kind);
            assert.match(v.reason, reason);
        });
    }

    test('status 3 before the hello is a fallback too (the program refused our hello)', () => {
        const {session} = setup();
        assert.equal(session.exited({code: 3, signal: null}).kind, 'unfit');
    });

    test('the host\'s own verdict wins over the exit it caused', () => {
        const {session, clock} = setup();
        clock.advance(HELLO_TIMEOUT_MS);
        assert.equal(session.exited({code: null, signal: 9}).kind, 'unfit');
    });

    test('after the end nothing runs: no timer, no write, no message', () => {
        for (const end of ['close', 'exit', 'verdict'] as const) {
            const {session, wire, clock, messages} = setup();
            session.feed(bytes(HELLO));
            if (end === 'close') session.close();
            else if (end === 'exit') session.exited({code: 1, signal: null});
            else session.feed(bytes('x\n'.repeat(MAX_REJECTED_LINES)));
            const written = wire.lines.length;
            assert.equal(clock.pending, 0, `${end}: no timer`);
            assert.equal(session.push({type: 'close'}), false);
            session.feed(bytes('{"type":"click","key":"a"}\n'));
            clock.advance(PING_INTERVAL_MS * 10);
            assert.equal(wire.lines.length, written, `${end}: nothing written`);
            assert.deepEqual(messages, [], `${end}: nothing delivered`);
            assert.equal(session.ready, false);
            session.close();
        }
    });

    test('closing before the hello: the hello timer is gone, a write finishing later does nothing', () => {
        const {session, wire, clock} = setup(false);
        session.close();
        assert.equal(clock.pending, 0);
        wire.finish();
        assert.equal(wire.lines.length, 1);
        assert.equal(wire.kills, 0, 'close does not kill: the supervisor closes the process');
    });
});
