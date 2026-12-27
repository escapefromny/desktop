// MacKeysTile against a real CabbieController and a recording bus: what the
// tile shows as the daemon comes and goes, and what a click and the toggle
// keybinding send.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {NOT_RUNNING_SUBTITLE, PAUSED_SUBTITLE} from '../src/cabbie/tile.js';
import {flush} from './fakes.js';
import {appear, daemonReports, OWNER, setup, STATUS, TERM} from './tile-support.js';

describe('tile state through the controller', () => {
    for (const preference of [true, false]) {
        test(`preference ${preference}: absent, then present, then gone`, async () => {
            const t = setup(preference);
            t.tile.start();
            assert.deepEqual(t.shell.last.view, {
                title: 'Mac keys', subtitle: NOT_RUNNING_SUBTITLE, checked: preference,
                action: 'preference', menuEnabled: false,
            });
            assert.deepEqual(t.shell.last.entries, []);

            t.controller.daemonAppeared(OWNER);
            // Present, Status() not answered yet: no subtitle, no menu.
            assert.deepEqual(t.shell.last.view, {
                title: 'Mac keys', subtitle: null, checked: preference,
                action: 'preference', menuEnabled: false,
            });
            t.bus.statusReplies.at(-1)!.resolve({...STATUS, enabled: preference});
            await flush();
            assert.deepEqual(t.shell.last.view, {
                title: 'Mac keys', subtitle: null, checked: preference,
                action: 'preference', menuEnabled: true,
            });
            assert.equal(t.shell.last.entries.length, 5);

            t.controller.daemonVanished();
            assert.deepEqual(t.shell.last.view, {
                title: 'Mac keys', subtitle: NOT_RUNNING_SUBTITLE, checked: preference,
                action: 'preference', menuEnabled: false,
            });
            assert.deepEqual(t.shell.last.entries, []);
        });
    }

    test('preference on, daemon off: Paused, unchecked, a click re-applies', async () => {
        const t = setup(true);
        t.tile.start();
        await appear(t, true);
        await daemonReports(t, false);
        assert.deepEqual(t.shell.last.view, {
            title: 'Mac keys', subtitle: PAUSED_SUBTITLE, checked: false,
            action: 'reapply', menuEnabled: true,
        });
        t.bus.take();
        t.shell.handlers!.click();
        assert.deepEqual(t.bus.take(), [['SetEnabled', true], ['SetFocus', TERM]]);
        assert.deepEqual(t.saved, []);
    });

    test('preference off, daemon on: checked, a click re-applies off', async () => {
        const t = setup(false);
        t.tile.start();
        await appear(t, false);
        await daemonReports(t, true);
        assert.deepEqual(t.shell.last.view, {
            title: 'Mac keys', subtitle: null, checked: true,
            action: 'reapply', menuEnabled: true,
        });
        t.bus.take();
        t.shell.handlers!.click();
        assert.deepEqual(t.bus.take(), [['SetEnabled', false]]);
        assert.deepEqual(t.saved, []);
    });

    test('Status() without a boolean enabled follows the preference', async () => {
        const t = setup(true);
        t.tile.start();
        await appear(t, 'on');
        assert.equal(t.shell.last.view.checked, true);
        assert.equal(t.shell.last.view.subtitle, null);
        assert.equal(t.shell.last.view.action, 'preference');
    });

    test('a daemon that reappears gets the preference again and the tile follows', async () => {
        const t = setup(true);
        t.tile.start();
        await appear(t, true);
        t.controller.daemonVanished();
        t.bus.take();
        t.controller.daemonAppeared(':1.99');
        assert.deepEqual(t.bus.take(), [['SetEnabled', true], ['SetFocus', TERM], ['Status']]);
        t.bus.statusReplies.at(-1)!.resolve({...STATUS, enabled: true});
        await flush();
        assert.equal(t.shell.last.view.subtitle, null);
        assert.equal(t.shell.last.view.menuEnabled, true);
    });

    test('no cabbie (tileState null): shown as absent with the preference off', () => {
        const t = setup(true);
        t.dropController();
        t.tile.start();
        assert.deepEqual(t.shell.last.view, {
            title: 'Mac keys', subtitle: NOT_RUNNING_SUBTITLE, checked: false,
            action: 'preference', menuEnabled: false,
        });
    });
});

test('a Status() that fails leaves the tile present without a menu', async () => {
    const t = setup(true);
    t.tile.start();
    t.controller.daemonAppeared(OWNER);
    t.bus.statusReplies.at(-1)!.reject(new Error('no reply'));
    await flush();
    assert.deepEqual(t.shell.last.view, {
        title: 'Mac keys', subtitle: null, checked: true, action: 'preference', menuEnabled: false,
    });
});

describe('click and keybinding', () => {
    for (const daemon of ['absent', 'present'] as const) {
        for (const preference of [true, false]) {
            test(`preference ${preference}, daemon ${daemon}: a click flips the preference`, async () => {
                const t = setup(preference);
                t.tile.start();
                if (daemon === 'present') await appear(t, preference);
                t.bus.take();
                t.shell.handlers!.click();
                assert.deepEqual(t.saved, [!preference]);
                assert.equal(t.controller.enabled, !preference);
                const expected = daemon === 'absent' ? []
                    : preference ? [['SetEnabled', false]]
                    : [['SetEnabled', true], ['SetFocus', TERM]];
                assert.deepEqual(t.bus.take(), expected);
                // Present, the tile follows the daemon's own state, which
                // changes when it reports the SetEnabled back.
                if (daemon === 'present') await daemonReports(t, !preference);
                assert.equal(t.shell.last.view.checked, !preference);
                assert.equal(t.shell.last.view.action, 'preference');
            });
        }
    }

    async function outcome(how: 'click' | 'press', preference: boolean, daemonEnabled: boolean | null) {
        const t = setup(preference);
        t.tile.start();
        if (daemonEnabled !== null) await appear(t, daemonEnabled);
        t.bus.take();
        if (how === 'click') t.shell.handlers!.click();
        else t.shell.press();
        return {calls: t.bus.take(), saved: t.saved, view: t.shell.last.view};
    }

    for (const preference of [true, false]) {
        for (const daemonEnabled of [null, true, false]) {
            test(`preference ${preference}, daemon ${daemonEnabled}: a key press does what a click does`, async () => {
                assert.deepEqual(
                    await outcome('press', preference, daemonEnabled),
                    await outcome('click', preference, daemonEnabled),
                );
            });
        }
    }

    test('the keybinding is the toggle-mac-keys setting', () => {
        const t = setup(true);
        t.tile.start();
        assert.deepEqual([...t.shell.keybindings.keys()], ['toggle-mac-keys']);
    });
});
