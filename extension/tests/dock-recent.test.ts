import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {buildItems} from '../src/dock/model.js';
import {afterLaunch, cleanRecent, isLaunch, LaunchWatch, recentToShow, sameList, trackable} from '../src/dock/recent.js';
import {RECENT_MAX} from '../src/dock/tuning.js';

const none = () => false;
const all = () => true;
const among = (ids: string[]) => (id: string) => ids.includes(id);

describe('dock recent apps: which ids count', () => {
    test('desktop-file ids only', () => {
        assert.equal(trackable('org.gnome.Calculator.desktop'), true);
        for (const id of ['window:3', 'window:3.desktop', 'a/b.desktop', 'calc', '']) assert.equal(trackable(id), false, id);
    });

    test('three at most (the plan\'s number)', () => {
        assert.equal(RECENT_MAX, 3);
    });
});

describe('dock recent apps: a launch', () => {
    test('comes in at the front, newest first', () => {
        assert.deepEqual(afterLaunch([], 'a.desktop', none, all), ['a.desktop']);
        assert.deepEqual(afterLaunch(['a.desktop'], 'b.desktop', none, all), ['b.desktop', 'a.desktop']);
    });

    test('moves an app already in the list to the front, without a duplicate', () => {
        assert.deepEqual(afterLaunch(['a.desktop', 'b.desktop', 'c.desktop'], 'c.desktop', none, all),
            ['c.desktop', 'a.desktop', 'b.desktop']);
        assert.deepEqual(afterLaunch(['a.desktop', 'b.desktop'], 'a.desktop', none, all), ['a.desktop', 'b.desktop']);
    });

    test('pushes the oldest out past three', () => {
        assert.deepEqual(afterLaunch(['a.desktop', 'b.desktop', 'c.desktop'], 'd.desktop', none, all),
            ['d.desktop', 'a.desktop', 'b.desktop']);
    });

    test('a pinned app does not come in (the list is only cleaned)', () => {
        assert.deepEqual(afterLaunch(['a.desktop'], 'p.desktop', among(['p.desktop']), all), ['a.desktop']);
    });

    test('a window-backed app does not come in', () => {
        assert.deepEqual(afterLaunch(['a.desktop'], 'window:7', none, all), ['a.desktop']);
    });

    test('a launch also drops pinned and uninstalled ids and duplicates from the stored list', () => {
        assert.deepEqual(afterLaunch(['p.desktop', 'gone.desktop', 'a.desktop', 'a.desktop', 'b.desktop'], 'n.desktop',
            among(['p.desktop']), id => id !== 'gone.desktop'), ['n.desktop', 'a.desktop', 'b.desktop']);
    });

    test('a launched app that is not installed (lookup fails) does not come in', () => {
        assert.deepEqual(afterLaunch(['a.desktop'], 'x.desktop', none, among(['a.desktop'])), ['a.desktop']);
    });
});

describe('dock recent apps: cleaning and showing', () => {
    test('pinning takes an app off the list', () => {
        assert.deepEqual(cleanRecent(['a.desktop', 'b.desktop', 'c.desktop'], among(['b.desktop']), all),
            ['a.desktop', 'c.desktop']);
    });

    test('a hand-edited key: duplicates, window ids, more than three', () => {
        assert.deepEqual(cleanRecent(['a.desktop', 'a.desktop', 'window:1', 'b.desktop', 'c.desktop', 'd.desktop'], none, all),
            ['a.desktop', 'b.desktop', 'c.desktop']);
    });

    test('uninstalled apps are not shown, and the next ones move up', () => {
        assert.deepEqual(recentToShow(true, ['a.desktop', 'gone.desktop', 'b.desktop'], none, id => id !== 'gone.desktop'),
            ['a.desktop', 'b.desktop']);
    });

    test('nothing is shown while dock-show-recent is off', () => {
        assert.deepEqual(recentToShow(false, ['a.desktop'], none, all), []);
    });

    test('sameList', () => {
        assert.equal(sameList([], []), true);
        assert.equal(sameList(['a'], ['a']), true);
        assert.equal(sameList(['a', 'b'], ['b', 'a']), false);
        assert.equal(sameList(['a'], ['a', 'b']), false);
    });
});

describe('dock recent apps: in the dock (DK-9 order)', () => {
    const keys = (recent: string[], favorites: string[], running: string[]) =>
        buildItems({favorites, running, recent}, running.filter(id => !favorites.includes(id))).map(i => i.key);

    test('after the running apps, a separator and the recent apps, then the separator and Trash', () => {
        assert.deepEqual(keys(['a.desktop', 'b.desktop'], ['f.desktop'], ['r.desktop']), [
            'show-apps', 'app:f.desktop', 'app:r.desktop',
            'separator:recent', 'app:a.desktop', 'app:b.desktop', 'separator:trash', 'trash']);
    });

    test('a recent app that is running shows only in the running section', () => {
        assert.deepEqual(keys(['a.desktop', 'b.desktop'], [], ['a.desktop']), [
            'show-apps', 'app:a.desktop', 'separator:recent', 'app:b.desktop', 'separator:trash', 'trash']);
    });

    test('nothing to show: no extra separator', () => {
        assert.deepEqual(keys(['a.desktop'], [], ['a.desktop']), ['show-apps', 'app:a.desktop', 'separator:trash', 'trash']);
        assert.deepEqual(keys([], [], []), ['show-apps', 'separator:trash', 'trash']);
    });

    test('recent tiles are stopped, unpinned app tiles (click launches, menu and drag as a stopped app)', () => {
        const items = buildItems({favorites: [], running: [], recent: ['a.desktop']}, []);
        assert.deepEqual(items.find(i => i.key === 'app:a.desktop'),
            {kind: 'app', key: 'app:a.desktop', appId: 'a.desktop', pinned: false, running: false});
    });
});

describe('dock recent apps: telling a launch', () => {
    test('stopped (or never seen) -> starting or running is a launch', () => {
        assert.equal(isLaunch(undefined, 'starting'), true);
        assert.equal(isLaunch(undefined, 'running'), true);
        assert.equal(isLaunch('stopped', 'starting'), true);
        assert.equal(isLaunch('stopped', 'running'), true);
    });

    test('starting -> running, running -> running and anything -> stopped are not', () => {
        assert.equal(isLaunch('starting', 'running'), false);
        assert.equal(isLaunch('running', 'running'), false);
        assert.equal(isLaunch('starting', 'starting'), false);
        assert.equal(isLaunch('running', 'stopped'), false);
        assert.equal(isLaunch(undefined, 'stopped'), false);
    });

    test('LaunchWatch: one launch per start, again after a stop; seeded apps are not launches', () => {
        const w = new LaunchWatch();
        w.seed([{id: 'r.desktop', state: 'running'}]);
        assert.equal(w.note('r.desktop', 'running'), false);
        assert.equal(w.note('a.desktop', 'starting'), true);
        assert.equal(w.note('a.desktop', 'running'), false);
        assert.equal(w.size, 2);
        assert.equal(w.note('a.desktop', 'stopped'), false);
        assert.equal(w.size, 1);
        assert.equal(w.note('a.desktop', 'running'), true);
        // A launch that fails: starting -> stopped, then a new try.
        assert.equal(w.note('b.desktop', 'starting'), true);
        assert.equal(w.note('b.desktop', 'stopped'), false);
        assert.equal(w.note('b.desktop', 'starting'), true);
    });
});
