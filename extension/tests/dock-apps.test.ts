import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {AppResolver} from '../src/dock/apps.js';

interface FakeApp {
    id: string;
    tag: string;
}

/** A resolver over a fake app system whose lookup knows only `installed`, recording every lookup. */
function resolver(installed: FakeApp[]) {
    const lookups: string[] = [];
    const r = new AppResolver<FakeApp>(app => app.id, id => {
        lookups.push(id);
        return installed.find(a => a.id === id) ?? null;
    });
    return {r, lookups};
}

describe('dock apps: resolving ids to app objects', () => {
    test('a window-backed app that lookup does not know resolves through the running list', () => {
        const loose = {id: 'window:1', tag: 'running'};
        const {r} = resolver([]);
        assert.deepEqual(r.setRunning([loose]), ['window:1']);
        assert.equal(r.resolve('window:1'), loose);
    });

    test('the running object wins over the looked-up one, without a lookup', () => {
        const running = {id: 'a.desktop', tag: 'running'};
        const {r, lookups} = resolver([{id: 'a.desktop', tag: 'installed'}]);
        r.setRunning([running]);
        assert.equal(r.resolve('a.desktop'), running);
        assert.deepEqual(lookups, []);
    });

    test('an app that is not running (a pinned favorite) falls back to the lookup', () => {
        const installed = {id: 'fav.desktop', tag: 'installed'};
        const {r, lookups} = resolver([installed]);
        r.setRunning([{id: 'other.desktop', tag: 'running'}]);
        assert.equal(r.resolve('fav.desktop'), installed);
        assert.deepEqual(lookups, ['fav.desktop']);
    });

    test('before any running list, everything goes to the lookup', () => {
        const installed = {id: 'a.desktop', tag: 'installed'};
        const {r} = resolver([installed]);
        assert.equal(r.resolve('a.desktop'), installed);
    });

    test('an unknown id that is not running resolves to null', () => {
        const {r} = resolver([]);
        r.setRunning([]);
        assert.equal(r.resolve('window:7'), null);
    });

    test('a new running list replaces the old one: a stopped window-backed app is forgotten', () => {
        const {r} = resolver([]);
        r.setRunning([{id: 'window:1', tag: 'running'}]);
        r.setRunning([{id: 'window:2', tag: 'running'}]);
        assert.equal(r.resolve('window:1'), null);
        assert.equal(r.resolve('window:2')?.id, 'window:2');
    });

    test('setRunning returns the ids in the running list order, each once', () => {
        const {r} = resolver([]);
        const ids = r.setRunning([{id: 'b', tag: '1'}, {id: 'a', tag: '2'}, {id: 'b', tag: '3'}]);
        assert.deepEqual(ids, ['b', 'a']);
    });
});
