import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {buildItems, itemKeys, orderRunning, sameSlots, type DockItem} from '../src/dock/model.js';

const keys = (items: readonly DockItem[]) => items.map(i => i.key);

describe('dock model: running order', () => {
    test('new running apps are appended in the order given', () => {
        assert.deepEqual(orderRunning([], ['b', 'a'], []), ['b', 'a']);
    });

    test('the previous order is kept when the shell reorders its running list', () => {
        assert.deepEqual(orderRunning(['a', 'b', 'c'], ['c', 'a', 'b'], []), ['a', 'b', 'c']);
    });

    test('stopped apps drop out and new ones go to the end', () => {
        assert.deepEqual(orderRunning(['a', 'b', 'c'], ['d', 'c', 'a'], []), ['a', 'c', 'd']);
    });

    test('pinned apps are never in the running section', () => {
        assert.deepEqual(orderRunning(['a', 'b'], ['a', 'b', 'c'], ['b']), ['a', 'c']);
    });

    test('an app unpinned while running rejoins at the end', () => {
        const pinned = orderRunning([], ['a', 'b'], ['a']);
        assert.deepEqual(pinned, ['b']);
        assert.deepEqual(orderRunning(pinned, ['a', 'b'], []), ['b', 'a']);
    });

    test('duplicates in the running list appear once', () => {
        assert.deepEqual(orderRunning([], ['a', 'a', 'b'], []), ['a', 'b']);
    });
});

describe('dock model: items', () => {
    test('empty: Show Apps, separator, Trash', () => {
        assert.deepEqual(keys(buildItems({favorites: [], running: []}, [])),
            ['show-apps', 'separator:trash', 'trash']);
    });

    test('Show Apps first, favorites, running non-favorites, then separator and Trash', () => {
        const facts = {favorites: ['f1', 'f2'], running: ['r1', 'f2']};
        const items = buildItems(facts, orderRunning([], facts.running, facts.favorites));
        assert.deepEqual(keys(items),
            ['show-apps', 'app:f1', 'app:f2', 'app:r1', 'separator:trash', 'trash']);
    });

    test('pinned and running flags', () => {
        const items = buildItems({favorites: ['f1', 'f2'], running: ['f2', 'r1']}, ['r1']);
        const apps = items.filter(i => i.kind === 'app');
        assert.deepEqual(apps.map(a => a.kind === 'app' && [a.appId, a.pinned, a.running]), [
            ['f1', true, false],
            ['f2', true, true],
            ['r1', false, true],
        ]);
    });

    test('a favorite listed twice appears once', () => {
        assert.deepEqual(keys(buildItems({favorites: ['f', 'f'], running: []}, [])),
            ['show-apps', 'app:f', 'separator:trash', 'trash']);
    });

    test('a running app also in the running order as a favorite is not shown twice', () => {
        assert.deepEqual(keys(buildItems({favorites: ['f'], running: ['f']}, ['f'])),
            ['show-apps', 'app:f', 'separator:trash', 'trash']);
    });

    test('recent apps (when given) get their own separator before Trash and skip shown apps', () => {
        const items = buildItems({favorites: ['f'], running: ['r'], recent: ['x', 'f', 'r', 'y']}, ['r']);
        assert.deepEqual(keys(items), [
            'show-apps', 'app:f', 'app:r', 'separator:recent', 'app:x', 'app:y', 'separator:trash', 'trash',
        ]);
        const x = items.find(i => i.key === 'app:x');
        assert.ok(x && x.kind === 'app' && !x.pinned && !x.running);
    });

    test('no recent section when every recent app is already shown', () => {
        assert.deepEqual(keys(buildItems({favorites: ['f'], running: [], recent: ['f']}, [])),
            ['show-apps', 'app:f', 'separator:trash', 'trash']);
    });

    test('same slots ignores running state but not order', () => {
        const a = buildItems({favorites: ['f', 'g'], running: []}, []);
        const b = buildItems({favorites: ['f', 'g'], running: ['f']}, []);
        const c = buildItems({favorites: ['g', 'f'], running: []}, []);
        assert.ok(sameSlots(a, b));
        assert.ok(!sameSlots(a, c));
        assert.notEqual(itemKeys(a), itemKeys(c));
    });
});
