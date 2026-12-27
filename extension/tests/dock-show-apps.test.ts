// The Show Apps switch (DK-31): the item list with the tile on and off,
// the setting's key and its live path through the controller, and the
// menu and click of the items that lead the dock. The prefs row is in
// dock-prefs-show-apps.test.ts.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

import {clickAction} from '../src/dock/click.js';
import {DockController} from '../src/dock/controller.js';
import {type AppMenuFacts, menuFor} from '../src/dock/menu-model.js';
import type {AppFacts, DockItem} from '../src/dock/model.js';
import {buildItems, sameSlots} from '../src/dock/model.js';
import {
    CONFIG_KEYS, ICON_KEYS, ITEM_KEYS, readConfig, SHOW_APPS_BUTTON_KEY, SHOW_RECENT_KEY,
} from '../src/dock/settings.js';
import {FakeDockSettings, FakeEnv, RecordingView} from './dock-fakes.js';

const SCHEMA = readFileSync('schemas/org.gnome.shell.extensions.escapefromny.gschema.xml', 'utf8');
const keysOf = (items: readonly DockItem[]) => items.map(i => i.key);

/** Every combination the dock can show: nothing, favorites, running, recent, all of them. */
const CASES: [string, AppFacts, string[]][] = [
    ['nothing pinned, running or recent', {favorites: [], running: []}, []],
    ['favorites only', {favorites: ['a', 'b'], running: []}, []],
    ['running only', {favorites: [], running: ['e']}, ['e']],
    ['recent only', {favorites: [], running: [], recent: ['r']}, []],
    ['all', {favorites: ['a', 'b'], running: ['b', 'e'], recent: ['r', 's']}, ['e']],
];

/** What the tile-on list is today, per case (unchanged by DK-31). */
const ON: Record<string, string[]> = {
    'nothing pinned, running or recent': ['show-apps', 'separator:trash', 'trash'],
    'favorites only': ['show-apps', 'app:a', 'app:b', 'separator:trash', 'trash'],
    'running only': ['show-apps', 'app:e', 'separator:trash', 'trash'],
    'recent only': ['show-apps', 'separator:recent', 'app:r', 'separator:trash', 'trash'],
    'all': ['show-apps', 'app:a', 'app:b', 'app:e', 'separator:recent', 'app:r', 'app:s', 'separator:trash', 'trash'],
};

/** Tile off: no tile and no separator leading the dock. */
const OFF: Record<string, string[]> = {
    'nothing pinned, running or recent': ['trash'],
    'favorites only': ['app:a', 'app:b', 'separator:trash', 'trash'],
    'running only': ['app:e', 'separator:trash', 'trash'],
    'recent only': ['app:r', 'separator:trash', 'trash'],
    'all': ['app:a', 'app:b', 'app:e', 'separator:recent', 'app:r', 'app:s', 'separator:trash', 'trash'],
};

describe('show apps switch: buildItems', () => {
    for (const [name, facts, order] of CASES) {
        test(`${name}: on keeps the list as it was, off drops the tile and any leading separator`, () => {
            const on = buildItems(facts, order, true);
            const off = buildItems(facts, order, false);
            assert.deepEqual(keysOf(on), ON[name]);
            assert.deepEqual(keysOf(off), OFF[name]);
            assert.deepEqual(keysOf(buildItems(facts, order)), ON[name], 'the tile is on by default');
            assert.ok(!off.some(i => i.kind === 'show-apps'));
            assert.notEqual(off[0]?.kind, 'separator');
            assert.equal(off.at(-1)?.kind, 'trash');
            // Separators only ever sit between two items, never twice in a row.
            off.forEach((it, i) => {
                if (it.kind === 'separator') assert.ok(i > 0 && off[i - 1].kind !== 'separator' && i < off.length - 1);
            });
        });

        test(`${name}: toggling changes the slots; the same setting gives the same slots`, () => {
            const on = buildItems(facts, order, true);
            const off = buildItems(facts, order, false);
            assert.equal(sameSlots(on, off), false);
            assert.equal(sameSlots(off, buildItems(facts, order, false)), true);
            assert.equal(sameSlots(on, buildItems(facts, order, true)), true);
        });
    }

    test('off: app items are the same objects as on, in the same order (pinned and running flags too)', () => {
        const [, facts, order] = CASES[4];
        const apps = (items: DockItem[]) => items.filter(i => i.kind === 'app');
        assert.deepEqual(apps(buildItems(facts, order, false)), apps(buildItems(facts, order, true)));
        assert.deepEqual(buildItems(facts, order, false)[0], {kind: 'app', key: 'app:a', appId: 'a', pinned: true, running: false});
    });

    test('off with only running apps: the first running app leads, running', () => {
        assert.deepEqual(buildItems({favorites: [], running: ['e']}, ['e'], false)[0],
            {kind: 'app', key: 'app:e', appId: 'e', pinned: false, running: true});
    });
});

describe('show apps switch: the key', () => {
    test('dock-show-apps-button is a boolean, on by default', () => {
        const m = SCHEMA.match(/<key name="dock-show-apps-button" type="(\w+)">([\s\S]*?)<\/key>/);
        assert.ok(m);
        assert.equal(m[1], 'b');
        assert.match(m[2], /<default>true<\/default>/);
        assert.match(m[2], /<summary>Show Apps button in Dock<\/summary>/);
        assert.match(m[2], /<description>[^<]+<\/description>/);
        assert.match(m[2], /<description>[^<]*starts with its first app, or with Trash[^<]*Super\+A[^<]*<\/description>/);
        assert.equal(SHOW_APPS_BUTTON_KEY, 'dock-show-apps-button');
    });

    test('it sits in the schema right after dock-show-recent', () => {
        const names = [...SCHEMA.matchAll(/<key name="([\w-]+)"/g)].map(m => m[1]);
        assert.equal(names.indexOf(SHOW_APPS_BUTTON_KEY), names.indexOf(SHOW_RECENT_KEY) + 1);
    });

    test('it changes which items are shown: an item key, in no other group', () => {
        assert.ok((ITEM_KEYS as readonly string[]).includes(SHOW_APPS_BUTTON_KEY));
        for (const group of [CONFIG_KEYS, ICON_KEYS]) {
            assert.ok(!(group as readonly string[]).includes(SHOW_APPS_BUTTON_KEY));
        }
    });

    test('readConfig reads it', () => {
        const s = new FakeDockSettings();
        assert.equal(readConfig(s).showAppsButton, true);
        s.values.set(SHOW_APPS_BUTTON_KEY, false);
        assert.equal(readConfig(s).showAppsButton, false);
    });
});

describe('show apps switch: live, through the controller', () => {
    function started(facts: AppFacts) {
        const env = new FakeEnv();
        const view = new RecordingView();
        env.facts = facts;
        const ctl = new DockController(env, view, () => {});
        ctl.start();
        return {env, view, ctl, keys: () => keysOf(view.last.items)};
    }

    test('the key is followed: off drops the tile; on brings it back', () => {
        const {env, view, ctl, keys} = started({favorites: ['a', 'b'], running: ['e']});
        assert.deepEqual(keys(), ['show-apps', 'app:a', 'app:b', 'app:e', 'separator:trash', 'trash']);
        env.settings.set(SHOW_APPS_BUTTON_KEY, false);
        assert.equal(view.shown.length, 2);
        assert.deepEqual(keys(), ['app:a', 'app:b', 'app:e', 'separator:trash', 'trash']);
        assert.equal(view.last.config.showAppsButton, false);
        assert.equal(ctl.state?.items, view.last.items);
        env.settings.set(SHOW_APPS_BUTTON_KEY, true);
        assert.deepEqual(keys(), ['show-apps', 'app:a', 'app:b', 'app:e', 'separator:trash', 'trash']);
        ctl.stop();
        assert.equal(env.connections, 0);
    });

    test('off at start: the first build has no tile; app changes keep it off', () => {
        const env = new FakeEnv();
        env.settings.values.set(SHOW_APPS_BUTTON_KEY, false);
        const view = new RecordingView();
        env.facts = {favorites: ['a'], running: []};
        new DockController(env, view, () => {}).start();
        assert.deepEqual(keysOf(view.last.items), ['app:a', 'separator:trash', 'trash']);
        env.appsChanged({favorites: ['b', 'a'], running: ['x']});
        assert.deepEqual(keysOf(view.last.items), ['app:b', 'app:a', 'app:x', 'separator:trash', 'trash']);
        env.appsChanged({favorites: [], running: []});
        assert.deepEqual(keysOf(view.last.items), ['trash']);
    });

    test('the running order survives a toggle (no reshuffle of unpinned apps)', () => {
        const {env, keys} = started({favorites: [], running: ['x', 'y']});
        env.appsChanged({favorites: [], running: ['y', 'x']});
        assert.deepEqual(keys(), ['show-apps', 'app:x', 'app:y', 'separator:trash', 'trash']);
        env.settings.set(SHOW_APPS_BUTTON_KEY, false);
        assert.deepEqual(keys(), ['app:x', 'app:y', 'separator:trash', 'trash']);
    });
});

describe('show apps switch: menus and clicks of the leading item', () => {
    const off = buildItems({favorites: ['a'], running: []}, [], false);
    const facts: AppMenuFacts = {
        name: 'A', state: 'stopped', windows: [], actions: [], pinned: true, hasDesktopFile: true,
        favoritesWritable: true, openAtLogin: false,
    };
    const stopped = () => ({state: 'stopped' as const, focused: false, windows: [], focusedWindow: null});

    test('the first item is an app: its own menu and click, never the Show Apps ones', () => {
        const menu = menuFor(off[0], () => facts, false);
        assert.ok(menu && !JSON.stringify(menu).includes('show-app-grid'));
        const click = clickAction(off[0], false, stopped);
        assert.deepEqual(click, {kind: 'launch'});
        for (const item of off) {
            assert.notEqual(clickAction(item, false, stopped).kind, 'show-app-grid');
        }
    });
});
