// Tiles dragged along the program's dock and off it: what each may do, which
// drops make sense, and the settings change each is.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {arranged, dragOf, mayArrange, mayRemove, removed} from '../src/dock/arrange.js';
import {favoritesAfter} from '../src/dock/favorites.js';
import type {DockItem} from '../src/dock/model.js';
import type {Drag, Tile} from '../src/dock/protocol-tiles.js';

const app = (appId: string, pinned: boolean): DockItem => ({kind: 'app', key: `app:${appId}`, appId, pinned, running: !pinned});
const folder = (path: string): DockItem => ({kind: 'stack', key: `stack:${path}`, stack: 'folder', path});
const apps: DockItem = {kind: 'stack', key: 'stack:apps', stack: 'applications'};
const ITEMS: readonly DockItem[] = [
    {kind: 'show-apps', key: 'show-apps'},
    app('a', true), app('b', true), app('c', true), app('x', false),
    {kind: 'separator', key: 'separator:trash'},
    apps, folder('/d'), folder('/e'),
    {kind: 'trash', key: 'trash'},
];
const FACTS = {favoritesWritable: true, windowBacked: false};

const tiles = (drags: Record<string, Drag>): Map<string, Tile> => new Map([
    ['sep', {kind: 'separator', key: 'sep'}],
    ...Object.entries(drags).map(([key, drag]): [string, Tile] =>
        [key, {kind: 'app', key, name: key, icon: '', state: 'stopped', normalize: true, files: false, drag}]),
]);

describe('dock arrange: what a tile lets a drag do', () => {
    test('each kind of tile', () => {
        assert.deepEqual(ITEMS.map(i => dragOf(i, FACTS)),
            ['none', 'pinned', 'pinned', 'pinned', 'pin', 'none', 'remove', 'stack', 'stack', 'none']);
    });

    test('an app stays when favorites are locked, or it has nothing to pin', () => {
        const locked = {...FACTS, favoritesWritable: false};
        assert.equal(dragOf(app('a', true), locked), 'none');
        assert.equal(dragOf(app('x', false), locked), 'none');
        assert.equal(dragOf(app('window:3', false), {...FACTS, windowBacked: true}), 'none');
        assert.equal(dragOf(folder('/d'), locked), 'stack', 'stacks are the dock\'s own');
    });
});

describe('dock arrange: which drops make sense', () => {
    const t = tiles({a: 'pinned', b: 'pinned', x: 'pin', y: 'pin', s: 'stack', u: 'stack', apps: 'remove', trash: 'none'});

    test('only among its own, or for an app not pinned, the pinned', () => {
        for (const [key, before] of [['a', 'b'], ['a', null], ['x', 'a'], ['x', null], ['s', 'u'], ['s', null]] as const)
            assert.ok(mayArrange(t, key, before), `${key} before ${before}`);
        for (const [key, before] of [
            ['a', 'a'], ['a', 'x'], ['a', 's'], ['a', 'gone'], ['a', 'sep'], ['x', 'y'], ['x', 'x'], ['s', 'apps'], ['s', 'a'],
            ['apps', null], ['trash', null], ['sep', null], ['gone', null],
        ] as const) assert.ok(!mayArrange(t, key, before), `${key} before ${before}`);
    });

    test('only what can go is removed', () => {
        assert.deepEqual([...t.keys(), 'gone'].filter(k => mayRemove(t, k)), ['a', 'b', 's', 'u', 'apps']);
    });
});

describe('dock arrange: the change a drop is', () => {
    const after = (ids: string[], key: string, before: string | null) => {
        const r = arranged(ITEMS, key, before);
        assert.ok(r?.kind === 'favorites');
        return favoritesAfter(ids, id => ['a', 'b', 'c'].includes(id), r.change);
    };

    test('a pinned app moves; one that is not is pinned there', () => {
        const ids = ['a', 'b', 'c'];
        assert.deepEqual(after(ids, 'app:a', 'app:c'), ['b', 'a', 'c']);
        assert.deepEqual(after(ids, 'app:a', null), ['b', 'c', 'a']);
        assert.deepEqual(after(ids, 'app:c', 'app:a'), ['c', 'a', 'b']);
        assert.deepEqual(after(ids, 'app:x', 'app:b'), ['a', 'x', 'b', 'c']);
        assert.deepEqual(after(ids, 'app:x', null), ['a', 'b', 'c', 'x']);
        assert.equal(after(ids, 'app:a', 'app:b'), null, 'where it is already');
    });

    test('apps the dock does not show keep their places', () => {
        assert.deepEqual(after(['a', 'gone', 'b', 'c'], 'app:c', 'app:b'), ['a', 'gone', 'c', 'b']);
    });

    test('a tile it was to go before that has left since: at the end', () => {
        assert.deepEqual(after(['a', 'b', 'c'], 'app:a', 'app:gone'), ['b', 'c', 'a']);
    });

    test('a folder stack moves among the folders, not counting the Applications stack', () => {
        assert.deepEqual(arranged(ITEMS, 'stack:/e', 'stack:/d'), {kind: 'stacks', edit: {kind: 'move', path: '/e', to: 0}});
        assert.deepEqual(arranged(ITEMS, 'stack:/d', null), {kind: 'stacks', edit: {kind: 'move', path: '/d', to: 1}});
    });

    test('nothing else moves', () => {
        for (const key of ['show-apps', 'trash', 'stack:apps', 'separator:trash', 'gone']) assert.equal(arranged(ITEMS, key, null), null, key);
    });

    test('off the dock: unpinned, no longer a stack, or switched off', () => {
        assert.deepEqual(removed(ITEMS, 'app:b'), {kind: 'favorites', change: {kind: 'remove', appId: 'b'}});
        assert.deepEqual(removed(ITEMS, 'stack:/d'), {kind: 'stacks', edit: {kind: 'remove', path: '/d'}});
        assert.deepEqual(removed(ITEMS, 'stack:apps'), {kind: 'applications-off'});
        for (const key of ['app:x', 'show-apps', 'trash', 'separator:trash', 'gone']) assert.equal(removed(ITEMS, key), null, key);
    });
});
