// What the host logs or keeps of the program's text is bounded (PROTOCOL.md
// "Lines": at most 64 bytes of an unknown `type`, at most 200 bytes of the
// line), whatever the program sends: a megabyte `type` after the hello and
// as its first line, a line of each rejection class, and the keys, ids and
// uris named when a message is ignored.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {Sent} from '../src/dock/checks.js';
import {decodeHost} from '../src/dock/protocol-host.js';
import {decodeProgram} from '../src/dock/protocol-program.js';
import {shownTo, TYPE_SHOWN_BYTES} from '../src/dock/protocol-text.js';
import {describeError, MAX_DEPTH, MAX_LINE_BYTES, REJECT_CLASSES} from '../src/dock/protocol.js';
import {bytes, HELLO} from './dock-process-host-fakes.js';
import {setup} from './dock-process-session-setup.js';

/** The bound the review asked for: a log line or a verdict, whatever the program sent. */
const BOUND = 600;
const MIB = 1 << 20;
const bigType = (n = MIB) => `{"type":"${'x'.repeat(n)}"}`;

describe('dock host: shownTo cuts as the program\'s shown_to does', () => {
    test('whole when it fits; cut and marked when longer', () => {
        assert.equal(shownTo('abcd', 4), '"abcd"');
        assert.equal(shownTo('abcde', 4), '"abcd"…');
        assert.equal(shownTo('abc', 0), '""…');
        assert.equal(shownTo('', 0), '""');
        assert.equal(shownTo('a'.repeat(TYPE_SHOWN_BYTES), TYPE_SHOWN_BYTES), JSON.stringify('a'.repeat(TYPE_SHOWN_BYTES)));
        assert.equal(shownTo('a'.repeat(TYPE_SHOWN_BYTES + 1), TYPE_SHOWN_BYTES), `${JSON.stringify('a'.repeat(TYPE_SHOWN_BYTES))}…`);
    });

    test('a character is never cut in two: 2, 3 and 4 byte characters', () => {
        assert.equal(shownTo('aé', 2), '"a"…');
        assert.equal(shownTo('aé', 3), '"aé"');
        assert.equal(shownTo('a€', 3), '"a"…');
        assert.equal(shownTo('a€', 4), '"a€"');
        assert.equal(shownTo('a😀', 4), '"a"…', 'a surrogate pair is one character');
        assert.equal(shownTo('a😀', 5), '"a😀"');
        assert.equal(shownTo('😀😀', 4), '"😀"…');
    });

    test('what it shows is at most max bytes, quoted, for any length', () => {
        for (const text of ['é'.repeat(MIB), '😀'.repeat(MIB), 'x'.repeat(4 * MIB)]) {
            const out = shownTo(text, TYPE_SHOWN_BYTES);
            assert.ok(out.endsWith('"…'), out);
            const inner = JSON.parse(out.slice(0, -1)) as string;
            assert.ok(new TextEncoder().encode(inner).length <= TYPE_SHOWN_BYTES);
            assert.ok(text.startsWith(inner));
        }
    });
});

describe('dock host: an unknown type is named with at most 64 bytes of it', () => {
    test('the bound is the 64 bytes PROTOCOL.md names', () => {
        assert.equal(TYPE_SHOWN_BYTES, 64);
    });

    test('either direction: a megabyte type is cut and marked', () => {
        const p = decodeProgram(bigType());
        assert.ok(!p.ok);
        assert.equal(describeError(p.error), `unknown-type: program to host has no message "${'x'.repeat(TYPE_SHOWN_BYTES)}"…`);
        const h = decodeHost(bigType());
        assert.ok(!h.ok);
        assert.equal(describeError(h.error), `unknown-type: host to program has no message "${'x'.repeat(TYPE_SHOWN_BYTES)}"…`);
    });

    test('after the hello: the rejection\'s log line is short', () => {
        const {session, lines} = setup();
        session.feed(bytes(HELLO));
        session.feed(bytes(`${bigType()}\n`));
        const line = lines.find(l => l.includes('rejected a line: unknown-type'));
        assert.ok(line, lines.join('\n'));
        assert.ok(line.length < BOUND, `${line.length} chars`);
        assert.ok(line.includes(`"${'x'.repeat(TYPE_SHOWN_BYTES)}"…`), line);
        assert.equal(session.verdict, null);
        assert.ok(lines.every(l => l.length < BOUND), 'nothing else logged it whole');
    });

    test('as the first line: the fallback\'s reason is short', () => {
        const {session, lines} = setup();
        session.feed(bytes(`${bigType()}\n`));
        assert.equal(session.verdict?.kind, 'unfit');
        const reason = session.verdict!.reason;
        assert.ok(reason.length < BOUND, `${reason.length} chars`);
        assert.ok(reason.includes(`unknown-type: program to host has no message "${'x'.repeat(TYPE_SHOWN_BYTES)}"…`), reason);
        assert.ok(lines.every(l => l.length < BOUND));
    });
});

describe('dock host: a megabyte line of every rejection class is logged and judged short', () => {
    const big = 'x'.repeat(MIB);
    const lines: Record<(typeof REJECT_CLASSES)[number], () => Uint8Array> = {
        'too-long': () => new Uint8Array(MAX_LINE_BYTES + 1).fill(0x41),
        'not-utf8': () => Uint8Array.from([...bytes(`{"type":"${big}`), 0xff, ...bytes('"}')]),
        'too-deep': () => bytes(`${'['.repeat(MAX_DEPTH + 1)}"${big}"`),
        'bad-json': () => bytes(`{"type":"show-apps"} ${big}`),
        'not-object': () => bytes(`"${big}"`),
        'no-type': () => bytes(`{"type":["${big}"]}`),
        'unknown-type': () => bytes(bigType()),
        'bad-field': () => bytes(`{"type":"click","key":["${big}"]}`),
    };

    for (const kind of REJECT_CLASSES) {
        test(`${kind}: after the hello and as the first line`, () => {
            const after = setup();
            after.session.feed(bytes(HELLO));
            after.session.feed(lines[kind]());
            after.session.feed(bytes('\n'));
            const logged = after.lines.find(l => l.includes(`rejected a line: ${kind}`));
            assert.ok(logged, after.lines.join('\n'));
            assert.ok(after.lines.every(l => l.length < BOUND), after.lines.map(l => l.length).join(' '));

            const first = setup();
            first.session.feed(lines[kind]());
            first.session.feed(bytes('\n'));
            assert.equal(first.session.verdict?.kind, 'unfit');
            assert.ok(first.session.verdict!.reason.length < BOUND, `${first.session.verdict!.reason.length} chars`);
        });
    }
});

describe('dock host: why a message was ignored names at most 200 bytes of each thing', () => {
    const big = 'k'.repeat(MIB);
    test('every check that names the program\'s key, id or uri', () => {
        const s = new Sent();
        const whys = [
            s.check({type: 'click', key: big}),
            s.check({type: 'ask-menu', key: big}),
            s.check({type: 'drop-files', key: big, files: ['/a']}),
            s.check({type: 'command', key: big, command: {kind: 'open'}}),
            s.check({type: 'open-item', key: big, id: big}),
            s.check({type: 'enter-folder', key: big, uri: big, title: 't'}),
            s.check({type: 'show-folder', uri: big}),
        ];
        for (const why of whys) {
            assert.ok(why !== null);
            assert.ok(why.length < BOUND, `${why.length} chars`);
            assert.ok(why.includes(`"${'k'.repeat(200)}"…`), why);
        }
        s.sent({type: 'tiles', tiles: [{kind: 'app', key: 'app:a', name: 'a', icon: '', state: 'stopped', normalize: true, files: true, drag: 'none'}]});
        const why = s.check({type: 'command', key: 'app:a', command: {kind: big}});
        assert.equal(why, 'not in the last menu for "app:a"', 'a command is never named');
    });
});
