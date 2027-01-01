// One run of the dock program as the host talks to it: the handshake and
// its timeout, the queue with one write in flight, rejected lines, the
// ping, the exit, and that nothing runs once the session is over.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {MAX_MESSAGES_PER_SECOND, Session} from '../src/dock/session.js';
import {
    HELLO_TIMEOUT_MS, MAX_LINE_BYTES, MAX_QUEUED_BYTES, MAX_REJECTED_LINES, PING_INTERVAL_MS, PONG_TIMEOUT_MS,
} from '../src/dock/protocol.js';
import {bytes, FakeClock, FakeWire, HELLO, recordingLog} from './dock-process-host-fakes.js';
import {setup} from './dock-process-session-setup.js';

describe('dock host session: the handshake', () => {
    test('the host says hello at once and nothing else before the program has', () => {
        const {wire, session, readies} = setup();
        assert.deepEqual(wire.lines, ['{"type":"hello","version":4}']);
        assert.equal(session.ready, false);
        assert.equal(session.push({type: 'gap', place: 1}), false, 'nothing is queued before the hello');
        assert.equal(readies(), 0);
        assert.deepEqual(wire.lines.length, 1);
    });

    test('a matching hello: ready, the whole state flows', () => {
        const {wire, session, readies, clock} = setup();
        session.feed(bytes(HELLO));
        assert.equal(session.ready, true);
        assert.equal(readies(), 1);
        assert.deepEqual(wire.types(), ['hello', 'close']);
        assert.equal(session.verdict, null);
        clock.advance(HELLO_TIMEOUT_MS + 1);
        assert.equal(session.verdict, null, 'the hello timer is gone once it matched');
    });

    test('the hello split across chunks, with a \\r before its \\n', () => {
        const {session} = setup();
        for (const c of ['{"type":"hel', 'lo","version"', ':4}\r', '\n']) session.feed(bytes(c));
        assert.equal(session.ready, true);
    });

    test('no line in 10 s: fallback, killed', () => {
        const {clock, wire, session} = setup();
        clock.advance(HELLO_TIMEOUT_MS - 1);
        assert.equal(session.verdict, null);
        clock.advance(1);
        assert.equal(session.verdict?.kind, 'unfit');
        assert.match(session.verdict!.reason, /no hello/);
        assert.equal(wire.kills, 1);
        session.feed(bytes(HELLO));
        assert.equal(session.ready, false, 'a late hello changes nothing');
    });

    test('half a line in 10 s is no hello either', () => {
        const {clock, session} = setup();
        session.feed(bytes('{"type":"hello","version":4}'));
        clock.advance(HELLO_TIMEOUT_MS);
        assert.equal(session.verdict?.kind, 'unfit');
    });

    test('another version: fallback naming both', () => {
        const {wire, session} = setup();
        session.feed(bytes('{"type":"hello","version":3}\n'));
        assert.deepEqual(session.verdict, {kind: 'unfit', reason: 'it speaks protocol version 3, this host 4'});
        assert.equal(wire.kills, 1);
        assert.deepEqual(wire.types(), ['hello'], 'nothing but the hello was ever written');
    });

    for (const [name, line] of [
        ['garbage', 'GARBAGE\n'], ['another message first', '{"type":"click","key":"app:x"}\n'],
        ['an empty line', '\n'], ['a hello with no version', '{"type":"hello"}\n'], ['not utf-8', '\xff\n'],
    ] as const) {
        test(`a first line that is ${name}: fallback`, () => {
            const {session, wire} = setup();
            session.feed(name === 'not utf-8' ? new Uint8Array([0xff, 0x0a]) : bytes(line));
            assert.equal(session.verdict?.kind, 'unfit');
            assert.equal(wire.kills, 1);
        });
    }

    test('a first line past the cap: fallback, and the splitter never held it', () => {
        const {session} = setup();
        const big = new Uint8Array(MAX_LINE_BYTES + 10).fill(0x20);
        session.feed(big);
        assert.equal(session.verdict, null, 'still waiting for its end');
        session.feed(bytes('\n'));
        assert.equal(session.verdict?.kind, 'unfit');
        assert.match(session.verdict!.reason, /longer than/);
    });

    test('lines in the same chunk after the hello are read in order', () => {
        const {session, messages} = setup();
        session.feed(bytes(`${HELLO}{"type":"click","key":"a"}\n{"type":"show-apps"}\n`));
        assert.deepEqual(messages, [{type: 'click', key: 'a'}, {type: 'show-apps'}]);
    });

    test('a mismatch in the middle of a chunk: what follows is not read', () => {
        const {session, messages} = setup();
        session.feed(bytes('{"type":"hello","version":9}\n{"type":"click","key":"a"}\n'));
        assert.deepEqual(messages, []);
    });
});

describe('dock host session: writes', () => {
    test('one write in flight; the queue coalesces meanwhile; the latest of each goes', () => {
        const {wire, session} = setup(false);
        wire.finish(); // the hello
        session.feed(bytes(HELLO));
        assert.equal(wire.held, 1, 'the close from ready is in flight');
        for (let i = 0; i < 50; i++) session.push({type: 'gap', place: i});
        session.push({type: 'launched', key: 'app:a'});
        session.push({type: 'gap', place: null});
        assert.equal(wire.maxInFlight, 1);
        while (wire.held) wire.finish();
        assert.deepEqual(wire.messages().slice(1), [
            {type: 'close'}, {type: 'launched', key: 'app:a'}, {type: 'gap', place: null},
        ]);
    });

    test('the hello write finishing late holds the state back until it has', () => {
        const {wire, session} = setup(false);
        session.feed(bytes(HELLO));
        assert.equal(wire.lines.length, 1, 'only the hello, still in flight');
        wire.finish();
        assert.deepEqual(wire.types(), ['hello', 'close']);
    });

    test('a refused message is not queued and is logged once per type', () => {
        const {session, lines} = setup();
        session.feed(bytes(HELLO));
        const bad = {type: 'screen', width: NaN, height: 1, scale: 1, work: [0, 0, 1, 1]} as const;
        assert.equal(session.push(bad), false);
        assert.equal(session.push(bad), false);
        assert.equal(lines.filter(l => l.includes('a screen was not sent')).length, 1);
        assert.equal(session.verdict, null);
    });

    test('a program that never reads: the queue stays bounded, then it is killed as a death', () => {
        const {wire, session} = setup(false);
        wire.finish();
        session.feed(bytes(HELLO));
        // The close is in flight and never finishes: nothing more is written.
        const page = (key: string) => ({
            key, title: 'x'.repeat(1024 * 1024), uri: null, kind: 'applications' as const, usable: true, note: null, total: 0, items: [],
        });
        let n = 0;
        while (session.verdict === null && n < 100) session.push({type: 'stack', view: 'fan', display: 'stack', page: page(`s${n++}`)});
        assert.equal(session.verdict?.kind, 'death');
        assert.match(session.verdict!.reason, /has not read/);
        assert.ok(n * 1024 * 1024 >= MAX_QUEUED_BYTES && n < 20, `${n} pages`);
        assert.equal(wire.kills, 1);
        assert.equal(session.queued, 0, 'the queue is dropped at the end');
    });

    test('a failed write stops writing (logged once); the ping catches a program that lives on', () => {
        const {wire, session, clock, lines} = setup(false);
        wire.finish();
        session.feed(bytes(HELLO));
        wire.finish(false);
        session.push({type: 'gap', place: 2});
        assert.equal(wire.held, 0, 'nothing more is written');
        assert.equal(lines.filter(l => l.includes('writing to the program failed')).length, 1);
        clock.advance(PING_INTERVAL_MS + PONG_TIMEOUT_MS);
        assert.equal(session.verdict?.kind, 'death');
    });
});

describe('dock host session: what the program sends', () => {
    test('rejected lines: logged once per class, counted, killed at the limit', () => {
        const {session, lines, wire, messages, clock} = setup();
        session.feed(bytes(HELLO));
        for (let i = 0; i < MAX_REJECTED_LINES - 1; i++) {
            session.feed(bytes(i % 2 ? 'junk\n' : '[1]\n'));
            clock.advance(100);
        }
        assert.equal(session.verdict, null);
        assert.equal(lines.filter(l => l.includes('bad-json')).length, 1);
        assert.equal(lines.filter(l => l.includes('not-object')).length, 1);
        session.feed(bytes('{"type":"click","key":"ok"}\n'));
        assert.deepEqual(messages, [{type: 'click', key: 'ok'}], 'a good line still goes through');
        session.feed(bytes('{"type":"warp"}\n'));
        assert.equal(session.verdict?.kind, 'death');
        assert.match(session.verdict!.reason, new RegExp(`${MAX_REJECTED_LINES} lines`));
        assert.equal(wire.kills, 1);
    });

    test('a rejected line is logged with at most 200 bytes of it', () => {
        const {session, lines} = setup();
        session.feed(bytes(HELLO));
        session.feed(bytes(`{"type":"click","key":"${'k'.repeat(1000)}",}\n`));
        const line = lines.find(l => l.includes('rejected a line'))!;
        assert.ok(line.length < 400, line);
        assert.ok(line.endsWith('…'));
    });

    test('a too-long line after the hello is a rejection, not the end', () => {
        const {session, lines} = setup();
        session.feed(bytes(HELLO));
        session.feed(new Uint8Array(MAX_LINE_BYTES + 1).fill(0x41));
        session.feed(bytes('\n'));
        assert.equal(session.verdict, null);
        assert.ok(lines.some(l => l.includes('too-long')));
    });

    test('a second hello is ignored (logged once); a handler that throws is logged, not thrown', () => {
        const clock = new FakeClock();
        const wire = new FakeWire();
        const {log, lines} = recordingLog();
        const session = new Session(wire, clock, {ready: () => {}, message: () => {
            throw new Error('boom');
        }}, log);
        session.feed(bytes(HELLO + HELLO + HELLO));
        assert.equal(lines.filter(l => l.includes('second hello')).length, 1);
        assert.doesNotThrow(() => session.feed(bytes('{"type":"show-apps"}\n{"type":"show-apps"}\n')));
        assert.equal(lines.filter(l => l.includes('boom')).length, 1);
        assert.equal(session.verdict, null);
    });

    test('a ready that throws is logged, and the session goes on', () => {
        const wire = new FakeWire();
        const {log, lines} = recordingLog();
        const session = new Session(wire, new FakeClock(), {ready: () => {
            throw new Error('no state');
        }, message: () => {}}, log);
        session.feed(bytes(HELLO));
        assert.equal(session.ready, true);
        assert.ok(lines.some(l => l.includes('no state')));
    });

    test('a valid flood: past the budget in a second the rest are dropped, logged once', () => {
        const {session, messages, lines, clock} = setup();
        session.feed(bytes(HELLO));
        // A message the shell-command ceiling (dock-process-session-commands.test.ts) does not count.
        session.feed(bytes('{"type":"ask-menu","key":"app:a"}\n'.repeat(MAX_MESSAGES_PER_SECOND * 3)));
        assert.equal(messages.length, MAX_MESSAGES_PER_SECOND);
        assert.equal(lines.filter(l => l.includes('messages in a second')).length, 1);
        clock.advance(1000);
        session.feed(bytes('{"type":"ask-menu","key":"app:a"}\n'));
        assert.equal(messages.length, MAX_MESSAGES_PER_SECOND + 1, 'a new second, a new budget');
        assert.equal(session.verdict, null);
    });
});
