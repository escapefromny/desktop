// Folder change coalescing (DK-45): the structure and content classes
// with their own quiet periods and maximum delays, writes and attribute
// changes counted only for a Date Modified sort but a file finished
// writing under every sort (K9-03), the folder itself back, and the
// monitor event mapping. (Both classes together: dock-stacks-coalesce-both.)

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {
    type CoalescedChanges, changeClass, DEFAULT_TIMING, FOLDER_EVENT_KINDS, FolderChangeCoalescer,
    type FolderEventKind, monitorEventKind, type MonitorEventName,
} from '../src/dock/stacks/coalesce.js';
import {
    STACK_CONTENT_MAX_DELAY, STACK_CONTENT_QUIET, STACK_STRUCTURE_MAX_DELAY, STACK_STRUCTURE_QUIET,
} from '../src/dock/tuning.js';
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

describe('stack coalescing: the tuning values (DK-45)', () => {
    test('structure 250/1000 ms, content 1000/5000 ms, used by default', () => {
        assert.deepEqual([STACK_STRUCTURE_QUIET, STACK_STRUCTURE_MAX_DELAY, STACK_CONTENT_QUIET, STACK_CONTENT_MAX_DELAY],
            [SQ, SMAX, CQ, CMAX]);
        assert.deepEqual(DEFAULT_TIMING, {structure: {quiet: SQ, maxDelay: SMAX}, content: {quiet: CQ, maxDelay: CMAX}});
    });

    test('bad timings are refused for either class', () => {
        const t = new FakeTimer();
        const ok = {quiet: 10, maxDelay: 20};
        for (const bad of [{quiet: 0, maxDelay: 10}, {quiet: 10, maxDelay: 5}, {quiet: NaN, maxDelay: 10},
            {quiet: 10, maxDelay: NaN}, {quiet: -1, maxDelay: 10}]) {
            assert.throws(() => new FolderChangeCoalescer(t, () => {}, true, {structure: bad, content: ok}), RangeError);
            assert.throws(() => new FolderChangeCoalescer(t, () => {}, true, {structure: ok, content: bad}), RangeError);
        }
        assert.doesNotThrow(() => new FolderChangeCoalescer(t, () => {}, true, {structure: ok, content: {quiet: 5, maxDelay: 5}}));
    });
});

describe('stack coalescing: classes', () => {
    test('every kind has its class; only folder-gone has none', () => {
        const want: Record<FolderEventKind, string | null> = {
            'created': 'structure', 'deleted': 'structure', 'moved-in': 'structure', 'moved-out': 'structure',
            'renamed': 'structure', 'folder-created': 'structure', 'folder-changed': 'structure',
            'changed': 'content', 'changes-done': 'content', 'attribute-changed': 'content', 'folder-gone': null,
        };
        for (const k of FOLDER_EVENT_KINDS) assert.equal(changeClass(k), want[k], k);
        assert.equal(FOLDER_EVENT_KINDS.length, Object.keys(want).length);
    });

    test('monitor events map to kinds, children and the folder itself apart', () => {
        const child: Record<MonitorEventName, FolderEventKind | null> = {
            'changed': 'changed', 'changes-done-hint': 'changes-done', 'deleted': 'deleted', 'created': 'created',
            'attribute-changed': 'attribute-changed', 'pre-unmount': null, 'unmounted': 'folder-gone',
            'moved': 'renamed', 'renamed': 'renamed', 'moved-in': 'moved-in', 'moved-out': 'moved-out',
        };
        const folder: Record<MonitorEventName, FolderEventKind | null> = {
            'changed': 'folder-changed', 'changes-done-hint': 'folder-changed', 'deleted': 'folder-gone',
            'created': 'folder-created', 'attribute-changed': 'folder-changed', 'pre-unmount': null,
            'unmounted': 'folder-gone', 'moved': 'folder-changed', 'renamed': 'folder-changed',
            'moved-in': 'folder-created', 'moved-out': 'folder-gone',
        };
        for (const [e, k] of Object.entries(child)) assert.equal(monitorEventKind(e as MonitorEventName, false), k, `child ${e}`);
        for (const [e, k] of Object.entries(folder)) assert.equal(monitorEventKind(e as MonitorEventName, true), k, `folder ${e}`);
    });
});

describe('stack coalescing: structure', () => {
    test('one event flushes once, a quiet period later, leaving no timer', () => {
        const {timer, flushes, c} = setup();
        c.event('created');
        assert.equal(c.pending, true);
        timer.advance(SQ - 1);
        assert.equal(flushes.length, 0);
        timer.advance(1);
        assert.deepEqual(flushes, [{at: SQ, changes: {count: 1, kinds: ['created']}}]);
        assert.equal(c.pending, false);
        assert.equal(timer.pendingCount, 0);
    });

    test('a burst is one flush after its last event', () => {
        const {timer, flushes, c} = setup();
        for (let i = 0; i < 200; i++) c.event('created');
        timer.advance(100);
        c.event('deleted');
        timer.advance(SQ);
        assert.deepEqual(flushes, [{at: 100 + SQ, changes: {count: 201, kinds: ['created', 'deleted']}}]);
        assert.equal(timer.pendingCount, 0);
    });

    test('a long burst flushes every maximum delay, and once more after it stops', () => {
        const {timer, flushes, c} = setup();
        for (let t = 0; t <= 2500; t += 100) {
            if (t > 0) timer.advance(100);
            c.event('created');
        }
        assert.deepEqual(at(flushes), [SMAX, 2 * SMAX]);
        timer.advance(SQ);
        assert.deepEqual(at(flushes), [SMAX, 2 * SMAX, 2500 + SQ]);
        assert.equal(timer.pendingCount, 0);
    });

    test('the maximum delay counts from the first change not yet shown', () => {
        const {timer, flushes, c} = setup();
        c.event('renamed');
        timer.advance(SQ);
        timer.advance(500);
        for (let t = 0; t < 1500; t += 200) {
            c.event('created');
            timer.advance(200);
        }
        assert.deepEqual(at(flushes), [SQ, SQ + 500 + SMAX]);
    });

    test('the folder back (folder-created) and other folder events are structure', () => {
        for (const k of ['folder-created', 'folder-changed'] as const) {
            const {timer, flushes, c} = setup(false);
            c.event(k);
            timer.advance(SQ);
            assert.deepEqual(flushes, [{at: SQ, changes: {count: 1, kinds: [k]}}], k);
        }
    });
});

describe('stack coalescing: content', () => {
    test('counted (Date Modified): one write flushes after the content quiet period', () => {
        const {timer, flushes, c} = setup(true);
        c.event('changed');
        timer.advance(CQ - 1);
        assert.equal(flushes.length, 0);
        timer.advance(1);
        assert.deepEqual(flushes, [{at: CQ, changes: {count: 1, kinds: ['changed']}}]);
        assert.equal(timer.pendingCount, 0);
    });

    test('counted: a growing file (CHANGED every 800 ms for 12 s) flushes every 5 s, not per write', () => {
        const {timer, flushes, c} = setup(true);
        for (let t = 0; t <= 12000; t += 800) {
            if (t > 0) timer.advance(800);
            c.event('changed');
        }
        // The second batch starts with the write at 5600, the first after the flush at 5000.
        assert.deepEqual(at(flushes), [CMAX, 5600 + CMAX]);
        c.event('changes-done');
        timer.advance(CQ);
        assert.deepEqual(at(flushes), [CMAX, 5600 + CMAX, 12000 + CQ]);
        assert.equal(timer.pendingCount, 0);
    });

    test('not counted (any other sort): writes and attribute changes are dropped, no timer runs', () => {
        const {timer, flushes, c} = setup(false);
        for (const k of ['changed', 'attribute-changed', 'changed'] as const) c.event(k);
        assert.equal(c.pending, false);
        assert.equal(timer.pendingCount, 0);
        timer.advance(CMAX * 2);
        assert.equal(flushes.length, 0);
        c.event('created');
        c.event('changed');
        timer.advance(SQ);
        assert.deepEqual(flushes, [{at: CMAX * 2 + SQ, changes: {count: 1, kinds: ['created']}}]);
    });

    test('K9-03: a file finished writing (changes-done) counts under every sort, in the content class', () => {
        const {timer, flushes, c} = setup(false);
        c.event('changes-done');
        assert.equal(c.pending, true);
        timer.advance(CQ - 1);
        assert.equal(flushes.length, 0);
        timer.advance(1);
        assert.deepEqual(flushes, [{at: CQ, changes: {count: 1, kinds: ['changes-done']}}]);
        assert.equal(timer.pendingCount, 0);
    });

    test('K9-03: a slow download under Date Created (created empty, written for 12 s, closed): no re-read per write, ' +
        'one after it finished', () => {
        const {timer, flushes, c} = setup(false);
        c.event('created');
        timer.advance(SQ);
        assert.deepEqual(at(flushes), [SQ], 'read once, empty');
        for (let t = 0; t < 12000; t += 800) {
            timer.advance(800);
            c.event('changed');
            if (t % 3200 === 0) c.event('attribute-changed');
        }
        assert.deepEqual(at(flushes), [SQ], 'no re-read while it is written');
        assert.equal(timer.pendingCount, 0);
        const done = timer.now;
        c.event('changes-done');
        timer.advance(CMAX * 2);
        assert.deepEqual(at(flushes), [SQ, done + CQ]);
        assert.deepEqual(flushes[1].changes, {count: 1, kinds: ['changes-done']});
    });

    test('K9-03: several files finished in a burst are one re-read (the content quiet period), within its maximum delay', () => {
        const {timer, flushes, c} = setup(false);
        for (let i = 0; i < 20; i++) {
            c.event('changes-done');
            timer.advance(300);
        }
        timer.advance(CQ);
        assert.deepEqual(at(flushes), [CMAX, 20 * 300 - 300 + CQ]);
    });

    test('K9-03: turning content off keeps a waiting changes-done (with what came with it); writes alone are dropped', () => {
        const {timer, flushes, c} = setup(true);
        c.event('changed');
        c.event('changes-done');
        c.countContent = false;
        assert.equal(c.pending, true);
        timer.advance(CQ);
        assert.deepEqual(flushes, [{at: CQ, changes: {count: 2, kinds: ['changed', 'changes-done']}}]);
        c.countContent = true;
        c.event('changed');
        c.countContent = false;
        assert.equal(c.pending, false);
        assert.equal(timer.pendingCount, 0);
    });

    test('turning content off drops the content waiting and keeps structure; on again counts again', () => {
        const {timer, flushes, c} = setup(true);
        c.event('changed');
        timer.advance(100);
        c.event('created');
        c.countContent = false;
        assert.equal(c.countContent, false);
        timer.advance(SQ);
        assert.deepEqual(flushes, [{at: 100 + SQ, changes: {count: 1, kinds: ['created']}}]);
        assert.equal(timer.pendingCount, 0);
        c.event('changed');
        c.countContent = false;
        assert.equal(c.pending, false);
        c.countContent = true;
        c.event('attribute-changed');
        timer.advance(CQ);
        assert.equal(flushes.length, 2);
        assert.deepEqual(flushes[1].changes, {count: 1, kinds: ['attribute-changed']});
        c.event('changed');
        c.countContent = false;
        assert.equal(c.pending, false);
        assert.equal(timer.pendingCount, 0);
    });
});
