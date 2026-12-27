// CabbieController: enable toggle, daemon (re)appearance, Status and menu actions.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {CabbieController} from '../src/cabbie/controller.js';
import type {FocusTuple} from '../src/cabbie/focus.js';
import {FakeBus, FakeTimer, flush} from './fakes.js';

const TERM: FocusTuple = ['org.gnome.Ptyxis', 'org.gnome.Ptyxis', 'bash'];
const MAIL: FocusTuple = ['org.mozilla.Thunderbird', 'thunderbird', 'Inbox'];

const STATUS = {
    features: {macos_globals: true},
    settings: {option_chars: 'us'},
    setting_choices: {option_chars: ['off', 'us', 'abc']},
};

function setup(enabled: boolean) {
    const timer = new FakeTimer();
    const bus = new FakeBus();
    const logs: string[] = [];
    let changes = 0;
    const saved: boolean[] = [];
    let focus: FocusTuple | null = TERM;
    const controller = new CabbieController(
        {
            bus,
            timer,
            readWindowFocus: () => focus,
            onChanged: () => changes++,
            savePreference: e => saved.push(e),
            log: m => logs.push(m),
        },
        enabled,
    );
    return {
        timer,
        bus,
        logs,
        controller,
        changes: () => changes,
        saved,
        setWindow(next: FocusTuple | null) {
            focus = next;
        },
    };
}

describe('daemon appearance', () => {
    test('re-applies enabled, pushes focus and reads Status', () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        assert.deepEqual(t.bus.take(), [['SetEnabled', true], ['SetFocus', TERM], ['Status']]);
    });

    test('re-applies disabled and pushes no focus', () => {
        const t = setup(false);
        t.controller.daemonAppeared(':1.5');
        assert.deepEqual(t.bus.take(), [['SetEnabled', false], ['Status']]);
    });

    test('a restarted daemon gets the preference and the same focus again', () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.controller.daemonVanished();
        t.bus.take();
        t.controller.daemonAppeared(':1.6');
        assert.deepEqual(t.bus.take(), [['SetEnabled', true], ['SetFocus', TERM], ['Status']]);
    });

    test('a new owner without a vanish in between is still re-applied', () => {
        const t = setup(false);
        t.controller.daemonAppeared(':1.5');
        t.bus.take();
        t.controller.daemonAppeared(':1.6');
        assert.deepEqual(t.bus.take(), [['SetEnabled', false], ['Status']]);
    });

    test('the same owner again gets focus and Status but not the preference', () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.bus.take();
        t.controller.daemonAppeared(':1.5');
        assert.deepEqual(t.bus.take(), [['SetFocus', TERM], ['Status']]);
    });

    test('vanishing cancels a pending push and clears the model', async () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.bus.statusReplies[0].resolve(STATUS);
        await flush();
        assert.ok(t.controller.model !== null);
        t.setWindow(MAIL);
        t.controller.focusChanged();
        const before = t.changes();
        t.controller.daemonVanished();
        assert.equal(t.controller.model, null);
        assert.equal(t.changes(), before + 1);
        assert.equal(t.timer.pendingCount, 0);
    });

    test('appearing notifies once, before Status() answers', () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        assert.equal(t.controller.daemonPresent, true);
        assert.equal(t.controller.model, null);
        assert.equal(t.changes(), 1);
        t.controller.daemonAppeared(':1.6');
        assert.equal(t.changes(), 1, 'a new owner without a vanish is not a new appearance');
        t.controller.daemonVanished();
        assert.equal(t.controller.daemonPresent, false);
        assert.equal(t.changes(), 2);
    });

    test('appearing after stop does not notify', () => {
        const t = setup(true);
        t.controller.stop(false);
        t.controller.daemonAppeared(':1.5');
        assert.equal(t.controller.daemonPresent, false);
        assert.equal(t.changes(), 0);
    });

    test('stop clears daemonPresent', () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.controller.stop(false);
        assert.equal(t.controller.daemonPresent, false);
    });

    test('vanishing while absent does nothing', () => {
        const t = setup(true);
        t.controller.daemonVanished();
        assert.equal(t.changes(), 0);
    });
});

describe('enable toggle', () => {
    test('turning off calls SetEnabled(false) and stops pushing focus', () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.bus.take();
        t.setWindow(MAIL);
        t.controller.focusChanged();
        t.controller.setEnabled(false);
        assert.equal(t.controller.enabled, false);
        t.controller.focusChanged();
        t.controller.setOverview(true);
        t.timer.advance(1000);
        assert.deepEqual(t.bus.take(), [['SetEnabled', false]]);
    });

    test('turning on calls SetEnabled(true) and pushes focus at once', () => {
        const t = setup(false);
        t.controller.daemonAppeared(':1.5');
        t.bus.take();
        t.controller.setEnabled(true);
        assert.deepEqual(t.bus.take(), [['SetEnabled', true], ['SetFocus', TERM]]);
    });

    test('off then on re-pushes the unchanged focus', () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.controller.setEnabled(false);
        t.bus.take();
        t.controller.setEnabled(true);
        assert.deepEqual(t.bus.take(), [['SetEnabled', true], ['SetFocus', TERM]]);
    });

    test('while the daemon is absent it only records the preference', () => {
        const t = setup(true);
        t.controller.setEnabled(false);
        assert.deepEqual(t.bus.take(), []);
        t.controller.daemonAppeared(':1.5');
        assert.deepEqual(t.bus.take(), [['SetEnabled', false], ['Status']]);
    });

    test('notifies on change and ignores a repeat', () => {
        const t = setup(true);
        t.controller.setEnabled(true);
        assert.equal(t.changes(), 0);
        t.controller.setEnabled(false);
        assert.equal(t.changes(), 1);
    });
});

describe('Status', () => {
    test('a reply becomes the menu model', async () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        assert.equal(t.controller.model, null);
        t.bus.statusReplies[0].resolve(STATUS);
        await flush();
        assert.deepEqual(t.controller.model?.features.map(f => f.name), ['macos_globals']);
        assert.deepEqual(t.controller.model?.choiceGroups[0].value, 'us');
        assert.equal(t.changes(), 2, 'one for appearing, one for the model');
    });

    test('StatusChanged re-reads Status', async () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.bus.take();
        t.controller.statusChanged();
        assert.deepEqual(t.bus.take(), [['Status']]);
        t.bus.statusReplies[1].resolve({...STATUS, settings: {option_chars: 'abc'}});
        await flush();
        assert.equal(t.controller.model?.choiceGroups[0].value, 'abc');
    });

    test('StatusChanged while absent is ignored', () => {
        const t = setup(true);
        t.controller.statusChanged();
        assert.deepEqual(t.bus.take(), []);
    });

    test('a superseded reply is dropped even if it arrives last', async () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.controller.statusChanged();
        t.bus.statusReplies[1].resolve({...STATUS, settings: {option_chars: 'abc'}});
        await flush();
        t.bus.statusReplies[0].resolve(STATUS);
        await flush();
        assert.equal(t.controller.model?.choiceGroups[0].value, 'abc');
    });

    test('a reply after the daemon vanished is dropped', async () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.controller.daemonVanished();
        t.bus.statusReplies[0].resolve(STATUS);
        await flush();
        assert.equal(t.controller.model, null);
    });

    test('a reply after stop is dropped', async () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.controller.stop(false);
        t.bus.statusReplies[0].resolve(STATUS);
        await flush();
        assert.equal(t.controller.model, null);
        assert.equal(t.changes(), 1, 'only the appearance');
    });

    test('a failed call keeps the previous model and logs', async () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.bus.statusReplies[0].resolve(STATUS);
        await flush();
        const model = t.controller.model;
        t.controller.statusChanged();
        t.bus.statusReplies[1].reject(new Error('timeout'));
        await flush();
        assert.equal(t.controller.model, model);
        assert.deepEqual(t.logs, ['cabbie Status() failed: Error: timeout']);
    });

    test('a reply that is not a dict keeps the previous model and logs', async () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.bus.statusReplies[0].resolve('nope');
        await flush();
        assert.equal(t.controller.model, null);
        assert.deepEqual(t.logs, ['cabbie Status() reply is not a dict']);
    });
});

describe('menu actions', () => {
    test('SetFeature passes through', () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.bus.take();
        t.controller.setFeature('dialog_ergo', false);
        assert.deepEqual(t.bus.take(), [['SetFeature', 'dialog_ergo', false]]);
    });

    test('SetSetting types strings as s and booleans as b', () => {
        const t = setup(true);
        t.controller.daemonAppeared(':1.5');
        t.bus.take();
        t.controller.setSetting('capslock_mode', 'esc_and_cmd');
        t.controller.setSetting('multi_lang', true);
        assert.deepEqual(t.bus.take(), [
            ['SetSetting', 'capslock_mode', {signature: 's', value: 'esc_and_cmd'}],
            ['SetSetting', 'multi_lang', {signature: 'b', value: true}],
        ]);
    });

    test('work while Mac keys is off', () => {
        const t = setup(false);
        t.controller.daemonAppeared(':1.5');
        t.bus.take();
        t.controller.setFeature('user_b', true);
        assert.deepEqual(t.bus.take(), [['SetFeature', 'user_b', true]]);
    });

    test('send nothing while the daemon is absent', () => {
        const t = setup(true);
        t.controller.setFeature('user_a', true);
        t.controller.setSetting('option_chars', 'off');
        assert.deepEqual(t.bus.take(), []);
    });
});
