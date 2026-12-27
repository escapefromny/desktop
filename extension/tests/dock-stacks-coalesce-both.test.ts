// Folder change coalescing (DK-45), both classes together: content never
// delaying a structure flush, the earlier deadline winning with one flush
// clearing both, a recorded download, the folder itself going, and
// flushNow, cancel and destroy. (The classes alone: dock-stacks-coalesce.)

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {type CoalescedChanges, FOLDER_EVENT_KINDS, FolderChangeCoalescer} from '../src/dock/stacks/coalesce.js';
import {FakeTimer} from './fakes.js';

const SQ = 250;
const SMAX = 1000;
const CQ = 1000;
const CMAX = 5000;

function setup(countContent = true) {
    const timer = new FakeTimer();
    const flushes: {at: number; changes: CoalescedChanges}[] = [];
    const c = new FolderChangeCoalescer(timer, changes => flushes.push({at: timer.now, changes}), countContent);
    return {timer, flushes, c};
}

const at = (f: {at: number}[]) => f.map(x => x.at);

describe('stack coalescing: both classes', () => {
    test('content never delays a pending structure flush, and that flush clears both', () => {
        const {timer, flushes, c} = setup(true);
        c.event('created');
        for (let t = 0; t < 600; t += 50) {
            timer.advance(50);
            c.event('changed');
        }
        assert.deepEqual(flushes.map(f => f.at), [SQ]);
        assert.deepEqual(flushes[0].changes.kinds, ['created', 'changed']);
        // The writes at 50..200 ms; the one at 250 ms comes just after the flush.
        assert.equal(flushes[0].changes.count, 1 + 4);
        // The writes after the flush are a new content batch.
        timer.advance(CQ);
        assert.deepEqual(at(flushes), [SQ, 600 + CQ]);
        assert.equal(timer.pendingCount, 0);
    });

    test('content pending first: the earlier deadline (content quiet) wins over a later structure one', () => {
        const {timer, flushes, c} = setup(true);
        c.event('changed');
        timer.advance(900);
        c.event('deleted');
        timer.advance(100);
        assert.deepEqual(flushes, [{at: CQ, changes: {count: 2, kinds: ['deleted', 'changed']}}]);
        assert.equal(c.pending, false);
        assert.equal(timer.pendingCount, 0, 'the structure timers went with it');
        timer.advance(SMAX);
        assert.equal(flushes.length, 1);
    });

    test('a structure event while content waits flushes at the structure deadline', () => {
        const {timer, flushes, c} = setup(true);
        c.event('changed');
        timer.advance(100);
        c.event('created');
        timer.advance(SQ);
        assert.deepEqual(flushes, [{at: 100 + SQ, changes: {count: 2, kinds: ['created', 'changed']}}]);
        assert.equal(timer.pendingCount, 0);
    });

    test('content maximum delay beats a structure quiet period that would end later', () => {
        const {timer, flushes, c} = setup(true);
        for (let t = 0; t < 4900; t += 100) {
            c.event('changed');
            timer.advance(100);
        }
        c.event('created');
        timer.advance(100);
        assert.deepEqual(at(flushes), [CMAX]);
        assert.deepEqual(flushes[0].changes.kinds, ['created', 'changed']);
        assert.equal(timer.pendingCount, 0);
    });

    test('a download as P0.2 recorded it: two structure flushes (its changes-done ride on them), writes only for Date Modified', () => {
        const run = (countContent: boolean) => {
            const {timer, flushes, c} = setup(countContent);
            // Empty doc.pdf, then doc.pdf.part written for 12 s (CHANGED every 800 ms), then renamed over.
            for (const k of ['created', 'changes-done', 'created'] as const) c.event(k);
            for (let t = 0; t < 12000; t += 800) {
                timer.advance(800);
                c.event('changed');
            }
            c.event('changes-done');
            timer.advance(5);
            for (const k of ['deleted', 'created', 'changes-done'] as const) c.event(k);
            timer.advance(CMAX + CQ);
            return at(flushes);
        };
        assert.deepEqual(run(false), [SQ, 12005 + SQ]);
        const counted = run(true);
        assert.equal(counted[0], SQ);
        assert.ok(counted.length <= 2 + Math.ceil(12000 / CMAX), JSON.stringify(counted));
        assert.equal(counted.at(-1), 12005 + SQ);
    });
});

describe('stack coalescing: the folder itself, flushNow, cancel, destroy', () => {
    test('folder-gone flushes at once, with everything waiting, whether content counts or not', () => {
        for (const countContent of [true, false]) {
            const {timer, flushes, c} = setup(countContent);
            c.event('created');
            c.event('changed');
            timer.advance(10);
            c.event('folder-gone');
            assert.equal(flushes.length, 1);
            assert.equal(flushes[0].at, 10);
            assert.deepEqual(flushes[0].changes.kinds, countContent
                ? ['created', 'changed', 'folder-gone'] : ['created', 'folder-gone']);
            assert.equal(timer.pendingCount, 0);
        }
    });

    test('an event raised by the flush starts a new batch', () => {
        const timer = new FakeTimer();
        const seen: number[] = [];
        const c: FolderChangeCoalescer = new FolderChangeCoalescer(timer, changes => {
            seen.push(changes.count);
            if (seen.length === 1) c.event('created');
        }, true);
        c.event('deleted');
        timer.advance(SQ);
        assert.deepEqual(seen, [1]);
        assert.equal(c.pending, true);
        timer.advance(SQ);
        assert.deepEqual(seen, [1, 1]);
    });

    test('flushNow flushes what waits, once; with nothing waiting it does nothing', () => {
        const {timer, flushes, c} = setup(true);
        c.flushNow();
        assert.equal(flushes.length, 0);
        c.event('created');
        c.event('changed');
        c.flushNow();
        assert.deepEqual(flushes, [{at: 0, changes: {count: 2, kinds: ['created', 'changed']}}]);
        assert.equal(timer.pendingCount, 0);
        timer.advance(CMAX);
        assert.equal(flushes.length, 1);
    });

    test('cancel forgets both classes; destroy also ignores later events', () => {
        const {timer, flushes, c} = setup(true);
        c.event('created');
        c.event('changed');
        c.cancel();
        assert.equal(c.pending, false);
        assert.equal(timer.pendingCount, 0);
        c.event('created');
        c.destroy();
        assert.equal(timer.pendingCount, 0);
        for (const k of FOLDER_EVENT_KINDS) c.event(k);
        c.flushNow();
        timer.advance(CMAX);
        assert.equal(flushes.length, 0);
        assert.equal(c.pending, false);
    });
});
