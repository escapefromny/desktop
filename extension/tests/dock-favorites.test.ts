import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {favoritesAfter} from '../src/dock/favorites.js';

const installed = new Set(['a.desktop', 'b.desktop', 'c.desktop', 'd.desktop', 'new.desktop']);
const shown = (id: string) => installed.has(id);

describe('dock favorites: pinning', () => {
    test('at a position among the shown favorites', () => {
        assert.deepEqual(favoritesAfter(['a.desktop', 'b.desktop', 'c.desktop'], shown,
            {kind: 'add', appId: 'new.desktop', pos: 1}), ['a.desktop', 'new.desktop', 'b.desktop', 'c.desktop']);
        assert.deepEqual(favoritesAfter(['a.desktop', 'b.desktop'], shown,
            {kind: 'add', appId: 'new.desktop', pos: 0}), ['new.desktop', 'a.desktop', 'b.desktop']);
    });

    test('-1 or past the last: at the end', () => {
        const want = ['a.desktop', 'b.desktop', 'new.desktop'];
        assert.deepEqual(favoritesAfter(['a.desktop', 'b.desktop'], shown, {kind: 'add', appId: 'new.desktop', pos: -1}), want);
        assert.deepEqual(favoritesAfter(['a.desktop', 'b.desktop'], shown, {kind: 'add', appId: 'new.desktop', pos: 2}), want);
        assert.deepEqual(favoritesAfter(['a.desktop', 'b.desktop'], shown, {kind: 'add', appId: 'new.desktop', pos: 9}), want);
        assert.deepEqual(favoritesAfter([], shown, {kind: 'add', appId: 'new.desktop', pos: 0}), ['new.desktop']);
    });

    test('positions skip ids that are not shown, which stay where they are', () => {
        // gone.desktop is not installed: position 1 is before b, not before gone.
        assert.deepEqual(favoritesAfter(['a.desktop', 'gone.desktop', 'b.desktop'], shown,
            {kind: 'add', appId: 'new.desktop', pos: 1}), ['a.desktop', 'gone.desktop', 'new.desktop', 'b.desktop']);
        assert.deepEqual(favoritesAfter(['a.desktop', 'gone.desktop'], shown,
            {kind: 'add', appId: 'new.desktop', pos: -1}), ['a.desktop', 'gone.desktop', 'new.desktop']);
    });

    test('an app already in the key is not added again', () => {
        assert.equal(favoritesAfter(['a.desktop', 'new.desktop'], shown, {kind: 'add', appId: 'new.desktop', pos: 0}), null);
    });
});

describe('dock favorites: unpinning', () => {
    test('removes the app and keeps the rest, unknown ids too', () => {
        assert.deepEqual(favoritesAfter(['a.desktop', 'gone.desktop', 'b.desktop'], shown,
            {kind: 'remove', appId: 'a.desktop'}), ['gone.desktop', 'b.desktop']);
    });

    test('every copy of a listed-twice app goes', () => {
        assert.deepEqual(favoritesAfter(['a.desktop', 'b.desktop', 'a.desktop'], shown,
            {kind: 'remove', appId: 'a.desktop'}), ['b.desktop']);
    });

    test('an app not in the key: nothing to write', () => {
        assert.equal(favoritesAfter(['a.desktop'], shown, {kind: 'remove', appId: 'b.desktop'}), null);
    });
});

describe('dock favorites: moving', () => {
    test('positions count the other shown favorites, as the drag plans them', () => {
        const ids = ['a.desktop', 'b.desktop', 'c.desktop', 'd.desktop'];
        assert.deepEqual(favoritesAfter(ids, shown, {kind: 'move', appId: 'a.desktop', pos: 2}),
            ['b.desktop', 'c.desktop', 'a.desktop', 'd.desktop']);
        assert.deepEqual(favoritesAfter(ids, shown, {kind: 'move', appId: 'd.desktop', pos: 0}),
            ['d.desktop', 'a.desktop', 'b.desktop', 'c.desktop']);
        assert.deepEqual(favoritesAfter(ids, shown, {kind: 'move', appId: 'b.desktop', pos: 3}),
            ['a.desktop', 'c.desktop', 'd.desktop', 'b.desktop']);
    });

    test('its own place: nothing to write', () => {
        assert.equal(favoritesAfter(['a.desktop', 'b.desktop', 'c.desktop'], shown, {kind: 'move', appId: 'b.desktop', pos: 1}), null);
    });

    test('unknown ids keep their place', () => {
        assert.deepEqual(favoritesAfter(['a.desktop', 'gone.desktop', 'b.desktop', 'c.desktop'], shown,
            {kind: 'move', appId: 'c.desktop', pos: 1}), ['a.desktop', 'gone.desktop', 'c.desktop', 'b.desktop']);
    });

    test('a listed-twice app ends up once, at its new place', () => {
        assert.deepEqual(favoritesAfter(['a.desktop', 'b.desktop', 'a.desktop', 'c.desktop'], shown,
            {kind: 'move', appId: 'a.desktop', pos: 2}), ['b.desktop', 'c.desktop', 'a.desktop']);
    });

    test('an app not in the key is not moved in', () => {
        assert.equal(favoritesAfter(['a.desktop'], shown, {kind: 'move', appId: 'b.desktop', pos: 0}), null);
    });

    test('other duplicates in the key are collapsed to their first place', () => {
        assert.deepEqual(favoritesAfter(['a.desktop', 'b.desktop', 'a.desktop', 'c.desktop'], shown,
            {kind: 'move', appId: 'c.desktop', pos: 0}), ['c.desktop', 'a.desktop', 'b.desktop']);
    });
});
