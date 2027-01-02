import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {DockController, startController} from '../src/dock/controller.js';
import {ICON_KEYS, ITEM_KEYS} from '../src/dock/settings.js';
import {FakeEnv, RecordingView} from './dock-fakes.js';

function setup() {
    const env = new FakeEnv();
    const view = new RecordingView();
    const logs: string[] = [];
    const ctl = new DockController(env, view, m => logs.push(m));
    return {env, view, logs, ctl};
}

const keys = (view: RecordingView) => view.last.items.map(i => i.key);

describe('dock controller', () => {
    test('start shows the items for the settings', () => {
        const {env, view, ctl} = setup();
        env.facts = {favorites: ['f'], running: ['r']};
        ctl.start();
        assert.equal(view.shown.length, 1);
        assert.deepEqual(keys(view), ['show-apps', 'app:f', 'app:r', 'separator:trash', 'trash']);
        assert.deepEqual(view.last.config, {
            iconSize: 48, showIndicators: true, magnification: 88, animateOpening: true, opacity: 55, gridOpacity: 82,
            showAppsButton: true,
        });
        assert.equal(ctl.state?.items, view.last.items);
    });

    test('favorites, app-state and installed changes redisplay', () => {
        const {env, view, ctl} = setup();
        ctl.start();
        env.appsChanged({favorites: ['f'], running: []});
        assert.deepEqual(keys(view), ['show-apps', 'app:f', 'separator:trash', 'trash']);
        env.appsChanged({favorites: ['f'], running: ['b', 'a']});
        env.appsChanged({favorites: ['f'], running: ['a', 'b', 'c']});
        assert.deepEqual(keys(view), ['show-apps', 'app:f', 'app:b', 'app:a', 'app:c', 'separator:trash', 'trash']);
    });

    test('an out-of-range magnification from settings is clamped', () => {
        const {env, view, ctl} = setup();
        env.settings.values.set('dock-magnification', 4000);
        ctl.start();
        assert.equal(view.last.config.magnification, 128);
    });

    test('a failing refresh is logged and the next one recovers', () => {
        const {env, view, logs, ctl} = setup();
        ctl.start();
        env.failFacts = true;
        env.appsChanged({favorites: ['x'], running: []});
        assert.equal(view.shown.length, 1);
        assert.ok(logs.some(l => l.includes('dock: refresh failed')));
        env.failFacts = false;
        env.appsChanged({favorites: ['x'], running: []});
        assert.deepEqual(keys(view), ['show-apps', 'app:x', 'separator:trash', 'trash']);
    });

    test('stop drops every connection, destroys the view once and ignores later signals', () => {
        const {env, view, ctl} = setup();
        ctl.start();
        assert.equal(env.connections, ITEM_KEYS.length + ICON_KEYS.length + 1);
        const changes = [...env.appWatchers];
        ctl.stop();
        assert.equal(env.connections, 0);
        assert.equal(view.destroys, 1);
        assert.equal(ctl.state, null);
        for (const c of changes) c();
        ctl.refresh();
        ctl.stop();
        assert.equal(view.shown.length, 1);
        assert.equal(view.destroys, 1);
    });

    test('the recent apps keys refresh the items', () => {
        const {env, view, ctl} = setup();
        env.facts = {favorites: ['f'], running: [], recent: ['r.desktop']};
        ctl.start();
        assert.deepEqual(keys(view), ['show-apps', 'app:f', 'separator:recent', 'app:r.desktop', 'separator:trash', 'trash']);
        env.facts = {favorites: ['f'], running: [], recent: []};
        env.settings.set('dock-show-recent', false);
        assert.deepEqual(keys(view), ['show-apps', 'app:f', 'separator:trash', 'trash']);
        env.facts = {favorites: ['f'], running: [], recent: ['s.desktop']};
        env.settings.set('dock-recent-apps', ['s.desktop']);
        assert.deepEqual(keys(view), ['show-apps', 'app:f', 'separator:recent', 'app:s.desktop', 'separator:trash', 'trash']);
    });

    test('the icon normalization skip list re-shows the view', () => {
        const {env, view, ctl} = setup();
        ctl.start();
        env.settings.set('dock-icon-normalize-skip', ['dev.warp.Warp.desktop']);
        assert.equal(view.shown.length, 2);
    });

    test('startController tears down cleanly if start throws', () => {
        const env = new FakeEnv();
        const view = new RecordingView();
        env.settings.failConnect = true;
        assert.throws(() => startController(env, view, () => {}));
        assert.equal(view.destroys, 1);
        assert.equal(env.connections, 0);
    });
});
