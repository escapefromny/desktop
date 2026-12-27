// The host's coalescing queue: one message per slot, the latest, in the
// order they last changed; the byte cap; refused messages; taking and
// clearing.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import type {HostMessage} from '../src/dock/protocol-host.js';
import {HostQueue, slotOf} from '../src/dock/protocol-queue.js';
import type {Page} from '../src/dock/protocol-page.js';
import {MAX_QUEUED_BYTES} from '../src/dock/protocol.js';

const page = (key: string, total = 0): Page =>
    ({key, title: key, uri: null, kind: 'applications', usable: true, note: null, total, items: []});
const stack = (key: string, total = 0): HostMessage => ({type: 'stack', view: 'fan', display: 'stack', page: page(key, total)});
const gap = (place: number | null): HostMessage => ({type: 'gap', place});

/** Everything left, as JSON. */
function drain(q: HostQueue): unknown[] {
    const out: unknown[] = [];
    for (let line = q.take(); line !== null; line = q.take()) {
        const text = new TextDecoder().decode(line);
        assert.ok(text.endsWith('\n') && text.indexOf('\n') === text.length - 1, text);
        out.push(JSON.parse(text));
    }
    return out;
}

describe('dock protocol: the host queue', () => {
    test('slots: by type, and per stack and per launched app', () => {
        assert.equal(slotOf(gap(1)), 'gap');
        assert.equal(slotOf({type: 'close'}), 'close');
        assert.equal(slotOf({type: 'tiles', tiles: []}), 'tiles');
        assert.equal(slotOf(stack('stack:a')), 'stack:stack:a');
        assert.equal(slotOf({type: 'subfolder', page: page('stack:a')}), 'subfolder');
        assert.equal(slotOf({type: 'launched', key: 'app:a'}), 'launched:app:a');
        assert.equal(slotOf({type: 'ping', id: 3}), 'ping');
    });

    test('in order when nothing supersedes anything', () => {
        const q = new HostQueue();
        for (const m of [gap(1), {type: 'close'} as const, stack('stack:a'), stack('stack:b')]) assert.deepEqual(q.push(m), {kind: 'queued'});
        assert.equal(q.length, 4);
        assert.deepEqual(drain(q).map(m => (m as {type: string}).type), ['gap', 'close', 'stack', 'stack']);
        assert.equal(q.length, 0);
        assert.equal(q.bytes, 0);
        assert.equal(q.take(), null);
    });

    test('the latest of a slot replaces the queued one and moves to the back', () => {
        const q = new HostQueue();
        q.push(gap(1));
        q.push({type: 'menu', key: 'a', entries: []});
        q.push({type: 'close'});
        q.push(gap(2));
        q.push({type: 'menu', key: 'b', entries: []});
        assert.deepEqual(drain(q), [{type: 'close'}, {type: 'gap', place: 2}, {type: 'menu', key: 'b', entries: []}]);
    });

    test('stacks coalesce per key, launched per app', () => {
        const q = new HostQueue();
        q.push(stack('stack:a', 1));
        q.push(stack('stack:b', 1));
        q.push({type: 'launched', key: 'app:x'});
        q.push(stack('stack:a', 2));
        q.push({type: 'launched', key: 'app:y'});
        q.push({type: 'launched', key: 'app:x'});
        const got = drain(q).map(m => JSON.stringify(m));
        assert.deepEqual(got.map(s => JSON.parse(s).page?.key ?? JSON.parse(s).key), ['stack:b', 'stack:a', 'app:y', 'app:x']);
        assert.equal(JSON.parse(got[1]).page.total, 2);
    });

    test('bytes are counted exactly, through replacing and taking', () => {
        const q = new HostQueue();
        const size = (m: HostMessage) => {
            const p = new HostQueue();
            p.push(m);
            return p.bytes;
        };
        q.push({type: 'launched', key: 'app:é'});
        assert.equal(q.bytes, `{"type":"launched","key":"app:é"}\n`.length + 1);
        q.push(stack('stack:a'));
        q.push(stack('stack:a', 12345));
        assert.equal(q.bytes, size({type: 'launched', key: 'app:é'}) + size(stack('stack:a', 12345)));
        q.take();
        assert.equal(q.bytes, size(stack('stack:a', 12345)));
        q.clear();
        assert.deepEqual([q.length, q.bytes, q.take()], [0, 0, null]);
    });

    test('a push past the cap is refused as full and changes nothing', () => {
        const launched = (key: string): HostMessage => ({type: 'launched', key});
        const one = new HostQueue();
        one.push(launched('a'));
        const q = new HostQueue(one.bytes * 2);
        assert.deepEqual(q.push(launched('a')), {kind: 'queued'});
        assert.deepEqual(q.push(launched('b')), {kind: 'queued'}, 'exactly at the cap');
        assert.equal(q.bytes, q.maxBytes);
        assert.deepEqual(q.push(launched('c')), {kind: 'full'});
        assert.deepEqual(q.push(launched('a')), {kind: 'queued'}, 'replacing makes room for itself');
        assert.deepEqual(q.push(launched('bb')), {kind: 'full'});
        assert.deepEqual(drain(q), [{type: 'launched', key: 'b'}, {type: 'launched', key: 'a'}]);
        assert.equal(new HostQueue().maxBytes, MAX_QUEUED_BYTES);
        const small = new HostQueue();
        small.push(stack('stack:a', 1));
        const r = new HostQueue(small.bytes);
        r.push(stack('stack:a', 1));
        assert.deepEqual(r.push(stack('stack:a', 1_000_000)), {kind: 'full'}, 'a replacement that grows past the cap');
        assert.equal((drain(r)[0] as {page: Page}).page.total, 1, 'the queued one stays');
    });

    test('a message the program would reject is refused, not queued', () => {
        const q = new HostQueue();
        const r = q.push({type: 'screen', width: NaN, height: 1, scale: 1, work: [0, 0, 1, 1]});
        assert.ok(r.kind === 'refused' && r.error.reject === 'bad-field' && r.error.at === 'width', JSON.stringify(r));
        assert.equal(q.push(gap(-1)).kind, 'refused');
        assert.equal(q.push({type: 'launched', key: 'x'.repeat(5 * 1024 * 1024)}).kind, 'refused');
        assert.deepEqual([q.length, q.bytes], [0, 0]);
    });

    test('a stalled program: the queue stays one message per slot however much is pushed', () => {
        const q = new HostQueue();
        for (let i = 0; i < 10_000; i++) {
            q.push({type: 'screen', width: 1000 + i, height: 800, scale: 1, work: [0, 0, 1000 + i, 800]});
            q.push(gap(i % 7));
            q.push({type: 'tiles', tiles: [{kind: 'separator', key: `s${i}`}]});
            q.push(stack(`stack:${i % 3}`, i));
        }
        assert.equal(q.length, 6);
        assert.ok(q.bytes < 1024, `${q.bytes}`);
    });
});
