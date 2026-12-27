// MacKeysTile: the menu's items, and that stop() leaves nothing behind.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {TOGGLE_SHORTCUT_KEY} from '../src/cabbie/shortcut.js';
import {flush} from './fakes.js';
import {appear, setup, STATUS} from './tile-support.js';

describe('menu items', () => {
    test('a feature check sends SetFeature with the flipped value', async () => {
        const t = setup(true);
        t.tile.start();
        await appear(t, true);
        const check = t.shell.last.entries.find(e => e.kind === 'check')!;
        assert.equal(check.kind, 'check');
        t.bus.take();
        if (check.kind === 'check') t.shell.handlers!.choose(check.action);
        assert.deepEqual(t.bus.take(), [['SetFeature', 'terminal_ergo', false]]);
    });

    test('a radio choice sends SetSetting as a string variant', async () => {
        const t = setup(true);
        t.tile.start();
        await appear(t, true);
        const cmd = t.shell.last.entries.find(e => e.kind === 'radio' && e.label === 'Cmd')!;
        t.bus.take();
        if (cmd.kind === 'radio') t.shell.handlers!.choose(cmd.action!);
        assert.deepEqual(t.bus.take(), [
            ['SetSetting', 'capslock_mode', {signature: 's', value: 'cmd'}],
        ]);
    });

    test('a StatusChanged re-renders the menu', async () => {
        const t = setup(true);
        t.tile.start();
        await appear(t, true);
        t.controller.statusChanged();
        t.bus.statusReplies.at(-1)!.resolve({...STATUS, enabled: true, features: {terminal_ergo: false}});
        await flush();
        const check = t.shell.last.entries.find(e => e.kind === 'check');
        assert.equal(check?.kind === 'check' && check.checked, false);
    });

    test('a menu item from before the daemon vanished sends nothing', async () => {
        const t = setup(true);
        t.tile.start();
        await appear(t, true);
        t.controller.daemonVanished();
        t.bus.take();
        t.shell.handlers!.choose({kind: 'feature', name: 'terminal_ergo', on: false});
        t.shell.handlers!.choose({kind: 'setting', name: 'capslock_mode', value: 'cmd'});
        assert.deepEqual(t.bus.take(), []);
    });
});

describe('start and stop', () => {
    test('stop removes the keybinding, the subscription and the tile', async () => {
        const t = setup(true);
        t.tile.start();
        await appear(t, true);
        assert.equal(t.listeners.size, 1);
        assert.equal(t.shell.keybindings.size, 1);
        t.tile.stop();
        assert.equal(t.tile.started, false);
        assert.equal(t.listeners.size, 0);
        assert.equal(t.shell.keybindings.size, 0);
        assert.equal(t.shell.destroyed, 1);
        assert.deepEqual(t.shell.log, [
            'addTile', 'addKeybinding toggle-mac-keys', 'removeKeybinding toggle-mac-keys', 'destroy',
        ]);
    });

    test('after stop: no renders, and stale handlers do nothing', async () => {
        const t = setup(true);
        t.tile.start();
        await appear(t, true);
        const {handlers} = t.shell;
        const press = t.shell.keybindings.get(TOGGLE_SHORTCUT_KEY)!;
        t.tile.stop();
        const renders = t.shell.renders.length;
        t.bus.take();
        handlers!.click();
        press();
        handlers!.choose({kind: 'feature', name: 'terminal_ergo', on: false});
        t.controller.daemonVanished();
        assert.deepEqual(t.bus.take(), []);
        assert.deepEqual(t.saved, []);
        assert.equal(t.shell.renders.length, renders);
    });

    test('start twice adds one tile; stop twice removes once', () => {
        const t = setup(true);
        t.tile.start();
        t.tile.start();
        assert.equal(t.shell.tiles, 1);
        assert.equal(t.listeners.size, 1);
        t.tile.stop();
        t.tile.stop();
        assert.equal(t.shell.destroyed, 1);
    });

    test('stop before start does nothing', () => {
        const t = setup(true);
        t.tile.stop();
        assert.deepEqual(t.shell.log, []);
    });

    test('start after stop adds a fresh tile and keybinding', () => {
        const t = setup(false);
        t.tile.start();
        t.tile.stop();
        t.tile.start();
        assert.equal(t.shell.tiles, 2);
        assert.equal(t.shell.keybindings.size, 1);
        assert.equal(t.listeners.size, 1);
        assert.equal(t.shell.last.view.checked, false);
    });
});
