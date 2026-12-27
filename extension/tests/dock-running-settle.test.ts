// A running app that is not pinned shows once it has run RUNNING_SETTLE_MS
// (src/dock/running-settle.ts): a window that maps and closes at once (one
// frame at login) never moves the dock.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {RunningSettle} from '../src/dock/running-settle.js';

describe('running apps settle before they get a tile', () => {
    test('the first look shows everything already running', () => {
        const s = new RunningSettle(300);
        assert.deepEqual(s.filter(['a', 'b'], [], 0), {running: ['a', 'b'], wait: null});
    });

    test('a new app waits the settle time, then shows', () => {
        const s = new RunningSettle(300);
        s.filter(['a'], [], 0);
        assert.deepEqual(s.filter(['a', 'new'], [], 1000), {running: ['a'], wait: 300});
        assert.deepEqual(s.filter(['a', 'new'], [], 1100), {running: ['a'], wait: 200});
        assert.deepEqual(s.filter(['a', 'new'], [], 1299.5), {running: ['a'], wait: 0.5});
        assert.deepEqual(s.filter(['a', 'new'], [], 1300), {running: ['a', 'new'], wait: null});
    });

    test('a window that closes before it settles never shows (the login flash)', () => {
        const s = new RunningSettle(300);
        s.filter(['a'], [], 0);
        assert.deepEqual(s.filter(['a', 'flash'], [], 1000).running, ['a']);
        assert.deepEqual(s.filter(['a'], [], 1033), {running: ['a'], wait: null});
        assert.deepEqual(s.filter(['a'], [], 5000).running, ['a']);
    });

    test('run again after it stopped, it settles again (not from the first sighting)', () => {
        const s = new RunningSettle(300);
        s.filter([], [], 0);
        s.filter(['x'], [], 100);
        s.filter([], [], 150);
        assert.deepEqual(s.filter(['x'], [], 1000), {running: [], wait: 300});
        assert.deepEqual(s.filter(['x'], [], 1300).running, ['x']);
    });

    test('pinned apps pass through at once (only their dot changes)', () => {
        const s = new RunningSettle(300);
        s.filter([], ['fav'], 0);
        assert.deepEqual(s.filter(['fav', 'other'], ['fav'], 10), {running: ['fav'], wait: 300});
    });

    test('a shown app stays while it runs, unpinned or not', () => {
        const s = new RunningSettle(300);
        s.filter([], ['fav'], 0);
        s.filter(['fav'], ['fav'], 10);
        assert.deepEqual(s.filter(['fav'], [], 20), {running: ['fav'], wait: null});
        s.filter(['fav', 'b'], [], 30);
        s.filter(['fav', 'b'], [], 330);
        assert.deepEqual(s.filter(['b', 'fav'], [], 10_000).running, ['b', 'fav']);
    });

    test('the wait is for the soonest of several pending apps; order is kept', () => {
        const s = new RunningSettle(300);
        s.filter([], [], 0);
        s.filter(['late'], [], 100);
        assert.deepEqual(s.filter(['late', 'later'], [], 250), {running: [], wait: 150});
        assert.deepEqual(s.filter(['late', 'later'], [], 400), {running: ['late'], wait: 150});
        assert.deepEqual(s.filter(['late', 'later'], [], 550), {running: ['late', 'later'], wait: null});
    });

    test('a zero or negative settle shows at once', () => {
        for (const ms of [0, -5]) {
            const s = new RunningSettle(ms);
            s.filter([], [], 0);
            assert.deepEqual(s.filter(['a'], [], 1), {running: ['a'], wait: null});
        }
    });

    test('a clock that steps back does not show early', () => {
        const s = new RunningSettle(300);
        s.filter([], [], 1000);
        s.filter(['a'], [], 1000);
        assert.deepEqual(s.filter(['a'], [], 900), {running: [], wait: 400});
    });
});
