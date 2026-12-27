// Headless snake bridge: focus deduplication, retry policy, debounced
// MenusChanged refresh, refocus(), and clean stop/restart lifecycle.

import assert from 'node:assert/strict';
import {describe, test} from 'node:test';

import {sameWindow, type FocusedWindow} from '../src/snake-bridge/focus-key.js';
import {
    FocusBridge,
    MAX_RETRIES,
    MENUS_CHANGED_DEBOUNCE_MS,
    RETRY_MS,
    type FocusSnapshot,
} from '../src/snake-bridge/focus.js';
import {needsRetry} from '../src/snake-bridge/wire.js';
import {FakeTimer, flush, type Deferred} from './fakes.js';

function snap(windowId: number, busName = ':1.42', appId = 'org.example.App'): FocusSnapshot {
    return {
        appId,
        title: `Win ${windowId}`,
        windowId,
        pid: 1000 + windowId,
        busName,
        menubarPath: '',
        appMenuPath: '',
        appActionsPath: '',
        winActionsPath: '',
        wmClass: appId,
    };
}

function deferred(): Deferred<string> {
    let resolve!: (v: string) => void;
    let reject!: (e: unknown) => void;
    const promise = new Promise<string>((res, rej) => {
        resolve = res;
        reject = rej;
    });
    return {promise, resolve, reject};
}

const FULL_REPLY = JSON.stringify({app_name: 'App', items: [{id: 'k:app'}]});
const EMPTY_REPLY = JSON.stringify({app_name: 'App', items: []});
const SOURCE_EMPTY_REPLY = JSON.stringify({app_name: 'App', items: [{id: 'k:app'}], source_empty: true});

function harness(initial: FocusSnapshot | null = null) {
    const timer = new FakeTimer();
    const sent: FocusSnapshot[] = [];
    const replies: Deferred<string>[] = [];
    const logs: string[] = [];
    let current = initial;
    const bridge = new FocusBridge({
        timer,
        currentWindow: () => current,
        sendFocus: win => {
            sent.push(win);
            const d = deferred();
            replies.push(d);
            return d.promise;
        },
        log: m => logs.push(m),
    });
    return {
        timer,
        sent,
        replies,
        logs,
        bridge,
        setCurrent(win: FocusSnapshot | null) {
            current = win;
        },
    };
}

describe('sameWindow', () => {
    const one: FocusedWindow = {windowId: 101, busName: ':1.42'};
    const two: FocusedWindow = {windowId: 102, busName: ':1.42'};

    test('a second window of the same app is a new focus', () => {
        assert.equal(sameWindow(one, two), false);
    });

    test('the same window focused again is not', () => {
        assert.equal(sameWindow(one, {...one}), true);
    });

    test('the same window id with another bus name is a new focus', () => {
        assert.equal(sameWindow(one, {windowId: 101, busName: ':1.43'}), false);
    });

    test('nothing focused before is always a new focus', () => {
        assert.equal(sameWindow(null, one), false);
        assert.equal(sameWindow(null, {windowId: 0, busName: ''}), false);
    });
});

describe('needsRetry', () => {
    test('retries on empty items or source_empty', () => {
        assert.equal(needsRetry({app_name: 'x', items: []}), true);
        assert.equal(needsRetry({app_name: 'x', items: [{id: 'k:app'}], source_empty: true}), true);
    });

    test('does not retry a populated response', () => {
        assert.equal(needsRetry({app_name: 'x', items: [{id: 'k:app'}]}), false);
        assert.equal(needsRetry({app_name: 'x', items: [{id: 'k:app'}], source_empty: false}), false);
    });
});

describe('FocusBridge', () => {
    test('sends initial focus on start, deduplicates same window, sends second window of same app', () => {
        const w1 = snap(101);
        const w2 = snap(102);
        const h = harness(w1);
        h.bridge.start();
        h.bridge.onFocusChanged();
        assert.deepEqual(h.sent.map(w => w.windowId), [101]);

        h.setCurrent(w2);
        h.bridge.onFocusChanged();
        h.bridge.onFocusChanged();
        assert.deepEqual(h.sent.map(w => w.windowId), [101, 102]);

        h.setCurrent(w1);
        h.bridge.onFocusChanged();
        assert.deepEqual(h.sent.map(w => w.windowId), [101, 102, 101]);
    });

    test('retries up to MAX_RETRIES on empty or source_empty replies, then stops', async () => {
        const h = harness(snap(10));
        h.bridge.start();
        assert.equal(h.sent.length, 1);

        for (let i = 0; i < MAX_RETRIES; i++) {
            h.replies[i].resolve(i % 2 === 0 ? EMPTY_REPLY : SOURCE_EMPTY_REPLY);
            await flush();
            assert.equal(h.timer.pendingCount, 1);
            h.timer.advance(RETRY_MS - 1);
            assert.equal(h.sent.length, i + 1);
            h.timer.advance(1);
            assert.equal(h.sent.length, i + 2);
        }

        h.replies[MAX_RETRIES].resolve(EMPTY_REPLY);
        await flush();
        assert.equal(h.timer.pendingCount, 0);
        h.timer.advance(RETRY_MS * 2);
        assert.equal(h.sent.length, MAX_RETRIES + 1);
    });

    test('stops retrying once a reply has menus, or on D-Bus error / bad JSON', async () => {
        const h = harness(snap(10));
        h.bridge.start();
        h.replies[0].resolve(FULL_REPLY);
        await flush();
        assert.equal(h.timer.pendingCount, 0);

        h.setCurrent(snap(11));
        h.bridge.onFocusChanged();
        h.replies[1].reject(new Error('no snake'));
        await flush();
        assert.equal(h.timer.pendingCount, 0);
        assert.ok(h.logs.some(l => l.includes('FocusChanged error')));

        h.setCurrent(snap(12));
        h.bridge.onFocusChanged();
        h.replies[2].resolve('not-json');
        await flush();
        assert.equal(h.timer.pendingCount, 0);
    });

    test('a stale empty reply from an earlier window does not schedule a retry', async () => {
        const h = harness(snap(10));
        h.bridge.start();
        h.setCurrent(snap(11));
        h.bridge.onFocusChanged();

        h.replies[0].resolve(EMPTY_REPLY);
        await flush();
        assert.equal(h.timer.pendingCount, 0);
        assert.ok(h.logs.some(l => l.includes('superseded')));
    });

    test('losing focus cancels pending retry, invalidates in-flight call, and allows re-focusing same window', async () => {
        const w = snap(10);
        const h = harness(w);
        h.bridge.start();
        h.replies[0].resolve(EMPTY_REPLY);
        await flush();
        assert.equal(h.timer.pendingCount, 1);

        h.setCurrent(null);
        h.bridge.onFocusChanged();
        assert.equal(h.timer.pendingCount, 0);

        h.setCurrent(w);
        h.bridge.onFocusChanged();
        assert.equal(h.sent.length, 2);
    });

    test('MenusChanged coalesces bursts and refreshes after debounce, cancelled by focus change', () => {
        const h = harness(snap(10));
        h.bridge.start();
        assert.equal(h.sent.length, 1);

        h.bridge.menusChanged();
        h.timer.advance(MENUS_CHANGED_DEBOUNCE_MS - 50);
        h.bridge.menusChanged();
        h.timer.advance(MENUS_CHANGED_DEBOUNCE_MS - 1);
        assert.equal(h.sent.length, 1);
        h.timer.advance(1);
        assert.equal(h.sent.length, 2);

        // Pending MenusChanged is dropped when focus moves to another window.
        h.bridge.menusChanged();
        h.setCurrent(snap(11));
        h.bridge.onFocusChanged();
        assert.equal(h.sent.length, 3);
        h.timer.advance(MENUS_CHANGED_DEBOUNCE_MS * 2);
        assert.equal(h.sent.length, 3);
    });

    test('refocus re-sends the current window and cancels any pending MenusChanged debounce', () => {
        const h = harness(snap(10));
        h.bridge.start();
        h.bridge.menusChanged();
        h.bridge.refocus();
        assert.deepEqual(h.sent.map(w => w.windowId), [10, 10]);
        assert.equal(h.timer.pendingCount, 0);
    });

    test('stop cancels timers, drops in-flight replies, ignores events, and allows clean restart', async () => {
        const h = harness(snap(10));
        h.bridge.start();
        h.bridge.menusChanged();
        h.bridge.stop();
        assert.equal(h.timer.pendingCount, 0);

        h.replies[0].resolve(EMPTY_REPLY);
        await flush();
        assert.equal(h.timer.pendingCount, 0);

        h.bridge.onFocusChanged();
        h.bridge.menusChanged();
        h.bridge.refocus();
        h.timer.advance(RETRY_MS * 2);
        assert.equal(h.sent.length, 1);

        h.bridge.start();
        assert.equal(h.sent.length, 2);
    });
});
