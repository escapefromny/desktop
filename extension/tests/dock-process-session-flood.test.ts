// A flooding program (R1H-01): the per-second message budget drops a burst,
// and a flood of messages or of bytes that runs on for FLOOD_SECONDS is a
// death, so it ends in about a second instead of at the missed ping 25 s
// later. The rule is the pure `RateBudget`, driven here by explicit times;
// the session over it by the fake clock.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {
    type Admission, FLOOD_SECONDS, MAX_BYTES_PER_SECOND, MAX_MESSAGES_PER_SECOND, RateBudget,
} from '../src/dock/session-parts.js';
import {MAX_LINE_BYTES} from '../src/dock/protocol.js';
import {bytes, HELLO} from './dock-process-host-fakes.js';
import {setup} from './dock-process-session-setup.js';

/** `n` messages at `now`; what the budget made of each, counted. */
function burst(b: RateBudget, now: number, n: number): Record<Admission, number> {
    const counts = {admit: 0, drop: 0, flood: 0};
    for (let i = 0; i < n; i++) counts[b.admit(now)]++;
    return counts;
}

describe('dock host: the message budget', () => {
    test('the constants: 100 messages or two lines at the cap a second, a flood in the second of 2 seconds in a row over', () => {
        assert.equal(MAX_MESSAGES_PER_SECOND, 100);
        assert.equal(MAX_BYTES_PER_SECOND, 2 * MAX_LINE_BYTES);
        assert.equal(FLOOD_SECONDS, 2);
    });

    test('one second over is dropped, never a flood', () => {
        const b = new RateBudget(MAX_MESSAGES_PER_SECOND);
        assert.deepEqual(burst(b, 5000, MAX_MESSAGES_PER_SECOND * 50), {admit: 100, drop: 4900, flood: 0});
    });

    test('the second second running over: a flood from its 101st message, not before', () => {
        const b = new RateBudget(MAX_MESSAGES_PER_SECOND);
        burst(b, 5000, MAX_MESSAGES_PER_SECOND + 1);
        assert.deepEqual(burst(b, 6000, MAX_MESSAGES_PER_SECOND), {admit: 100, drop: 0, flood: 0});
        assert.equal(b.admit(6000), 'flood');
        assert.equal(b.admit(6999), 'flood');
    });

    test('exactly at the budget every second is no flood, however long', () => {
        const b = new RateBudget(MAX_MESSAGES_PER_SECOND);
        for (let s = 0; s < 10; s++) {
            assert.deepEqual(burst(b, 5000 + s * 1000, MAX_MESSAGES_PER_SECOND), {admit: 100, drop: 0, flood: 0});
        }
    });

    test('a second within the budget between two over it starts the count again', () => {
        const b = new RateBudget(MAX_MESSAGES_PER_SECOND);
        burst(b, 5000, 200);
        burst(b, 6000, 50);
        assert.deepEqual(burst(b, 7000, 200), {admit: 100, drop: 100, flood: 0});
        assert.deepEqual(burst(b, 8000, 101), {admit: 100, drop: 0, flood: 1}, 'then two running again');
    });

    test('a second exactly at the budget between two over it starts the count again (101, 100, 101)', () => {
        const b = new RateBudget(MAX_MESSAGES_PER_SECOND);
        burst(b, 5000, 101);
        assert.deepEqual(burst(b, 6000, 100), {admit: 100, drop: 0, flood: 0});
        assert.deepEqual(burst(b, 7000, 101), {admit: 100, drop: 1, flood: 0}, 'at the limit is not over it');
        assert.equal(burst(b, 8000, 101).flood, 1, 'and 101 the next second is two running');
    });

    test('"running": the next window starts within a second of the over one\'s end', () => {
        const near = new RateBudget(MAX_MESSAGES_PER_SECOND);
        burst(near, 5000, 101);
        assert.equal(burst(near, 6999, 101).flood, 1, 'starts 999 ms after the end: running on');
        const quiet = new RateBudget(MAX_MESSAGES_PER_SECOND);
        burst(quiet, 5000, 101);
        assert.equal(burst(quiet, 7000, 101).flood, 0, 'a whole quiet second between: a new count');
    });

    test('a window is a second from its first message: 999 ms later is the same one', () => {
        const b = new RateBudget(MAX_MESSAGES_PER_SECOND);
        burst(b, 5000, 100);
        assert.equal(b.admit(5999), 'drop');
        assert.equal(b.admit(6000), 'admit');
    });
});

describe('dock host: a budget of amounts (bytes)', () => {
    test('an amount that crosses the limit is over; the window counts once however many cross after', () => {
        const b = new RateBudget(10);
        assert.equal(b.admit(5000, 10), 'admit', 'at the limit');
        assert.equal(b.admit(5000, 1), 'drop');
        assert.equal(b.admit(5500, 100), 'drop', 'still the first window over');
        assert.equal(b.admit(6000, 11), 'flood', 'the second running');
    });

    test('one amount past the limit in a window of its own: over at once', () => {
        const b = new RateBudget(10);
        assert.equal(b.admit(5000, 11), 'drop');
        assert.equal(b.admit(6000, 10), 'admit');
        assert.equal(b.admit(6001, 1), 'flood');
    });
});

describe('dock host session: a flood', () => {
    // A message the shell-command ceiling (dock-process-session-commands.test.ts) does not count.
    const LINE = '{"type":"ask-menu","key":"app:a"}\n';

    test('a sustained valid flood is a death a second in, its rest unread', () => {
        const {session, messages, wire, clock, lines} = setup();
        session.feed(bytes(HELLO));
        session.feed(bytes(LINE.repeat(300)));
        assert.equal(session.verdict, null, 'one second over: only dropped');
        clock.advance(1000);
        session.feed(bytes(LINE.repeat(300)));
        assert.deepEqual(session.verdict, {
            kind: 'death', reason: `it sent more than ${MAX_MESSAGES_PER_SECOND} messages a second in ${FLOOD_SECONDS} seconds in a row`,
        });
        assert.equal(wire.kills, 1);
        assert.equal(messages.length, 2 * MAX_MESSAGES_PER_SECOND, 'nothing past the flood is carried out');
        assert.equal(lines.filter(l => l.includes('messages in a second')).length, 1, 'the drops logged once');
        session.feed(bytes(LINE));
        assert.equal(messages.length, 2 * MAX_MESSAGES_PER_SECOND, 'nothing after the end');
    });

    test('a flood of rejected lines is still ended by the rejection limit', () => {
        const {session, wire} = setup();
        session.feed(bytes(HELLO));
        session.feed(bytes('nope\n'.repeat(150)));
        assert.equal(session.verdict?.kind, 'death');
        assert.match(session.verdict!.reason, /lines the host rejected/);
        assert.equal(wire.kills, 1);
    });

    test('a burst, then the program at a human rate: it lives', () => {
        const {session, messages, clock} = setup();
        session.feed(bytes(HELLO));
        session.feed(bytes(LINE.repeat(500)));
        for (let s = 0; s < 5; s++) {
            clock.advance(1000);
            session.feed(bytes(LINE.repeat(3)));
        }
        assert.equal(session.verdict, null);
        assert.equal(messages.length, MAX_MESSAGES_PER_SECOND + 15);
    });

    test('a sustained flood of bytes with no newline is a death a second in', () => {
        const {session, wire, clock} = setup();
        session.feed(bytes(HELLO));
        const chunk = new Uint8Array(64 * 1024).fill(0x78);
        const second = () => {
            for (let n = 0; n <= MAX_BYTES_PER_SECOND; n += chunk.length) session.feed(chunk);
        };
        second();
        assert.equal(session.verdict, null, 'one second over is not a flood');
        clock.advance(1000);
        second();
        assert.deepEqual(session.verdict, {
            kind: 'death', reason: `it wrote more than ${MAX_BYTES_PER_SECOND} bytes a second in ${FLOOD_SECONDS} seconds in a row`,
        });
        assert.equal(wire.kills, 1);
    });

    test('bytes at the budget every second, in lines at the cap: rejected, never a byte flood', () => {
        const {session, clock} = setup();
        session.feed(bytes(HELLO));
        const line = new Uint8Array(MAX_BYTES_PER_SECOND / 2).fill(0x78);
        line[line.length - 1] = 0x0a;
        for (let s = 0; s < 10; s++) {
            session.feed(line);
            session.feed(line);
            clock.advance(1000);
        }
        assert.equal(session.verdict, null);
    });

    test('before the hello too: a flood with no newline is a death, not a wait for the hello timeout', () => {
        const {session, wire, clock} = setup();
        const chunk = new Uint8Array(MAX_BYTES_PER_SECOND + 1).fill(0x78);
        session.feed(chunk);
        assert.equal(session.verdict, null);
        clock.advance(1000);
        session.feed(chunk);
        assert.equal(session.verdict?.kind, 'death');
        assert.match(session.verdict!.reason, /bytes a second/);
        assert.equal(wire.kills, 1);
    });
});
