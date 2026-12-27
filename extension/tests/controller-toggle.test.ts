// CabbieController: the menu's enable item against the daemon's own state,
// and re-applying the preference only to a new daemon owner (an emergency
// release holds across a lock).

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {CabbieController, type AppliedPreference} from '../src/cabbie/controller.js';
import type {FocusTuple} from '../src/cabbie/focus.js';
import {PAUSED_LABEL, TOGGLE_LABEL} from '../src/cabbie/status.js';
import {FakeBus, FakeTimer, flush} from './fakes.js';

const TERM: FocusTuple = ['org.gnome.Ptyxis', 'org.gnome.Ptyxis', 'bash'];
const OWNER = ':1.42';

const status = (enabled: unknown) => ({enabled, features: {macos_globals: true}});

/** A controller like the one index.ts builds on each extension enable. */
function setup(enabled: boolean, applied: AppliedPreference | null = null) {
    const bus = new FakeBus();
    const saved: boolean[] = [];
    const controller = new CabbieController(
        {
            bus,
            timer: new FakeTimer(),
            readWindowFocus: () => TERM,
            onChanged: () => {},
            savePreference: e => saved.push(e),
        },
        enabled,
        applied,
    );
    return {bus, saved, controller};
}

/** Appear as `owner` and answer the first Status() with the daemon's `enabled`. */
async function appear(t: ReturnType<typeof setup>, owner: string, daemonEnabled: unknown) {
    t.controller.daemonAppeared(owner);
    t.bus.statusReplies.at(-1)!.resolve(status(daemonEnabled));
    await flush();
}

/** The daemon disabled itself and said so: StatusChanged, then Status(). */
async function daemonReports(t: ReturnType<typeof setup>, daemonEnabled: boolean) {
    t.controller.statusChanged();
    t.bus.statusReplies.at(-1)!.resolve(status(daemonEnabled));
    await flush();
}

describe('enable item', () => {
    test('follows the preference before the daemon reports', () => {
        const on = setup(true);
        assert.deepEqual(on.controller.toggle, {label: TOGGLE_LABEL, checked: true, action: 'preference'});
        const off = setup(false);
        assert.deepEqual(off.controller.toggle, {label: TOGGLE_LABEL, checked: false, action: 'preference'});
    });

    test('follows the preference when Status() has no boolean enabled', async () => {
        const t = setup(true);
        await appear(t, OWNER, 'yes');
        assert.equal(t.controller.model?.enabled, null);
        assert.deepEqual(t.controller.toggle, {label: TOGGLE_LABEL, checked: true, action: 'preference'});
    });

    test('on and on: checked, and a click turns the preference off', async () => {
        const t = setup(true);
        await appear(t, OWNER, true);
        assert.deepEqual(t.controller.toggle, {label: TOGGLE_LABEL, checked: true, action: 'preference'});
        t.bus.take();
        t.controller.activateToggle();
        assert.deepEqual(t.saved, [false]);
        assert.deepEqual(t.bus.take(), []);
    });

    test('off and off: unchecked, and a click turns the preference on', async () => {
        const t = setup(false);
        await appear(t, OWNER, false);
        assert.deepEqual(t.controller.toggle, {label: TOGGLE_LABEL, checked: false, action: 'preference'});
        t.bus.take();
        t.controller.activateToggle();
        assert.deepEqual(t.saved, [true]);
        assert.deepEqual(t.bus.take(), []);
    });

    test('the preference change then reaches the daemon through setEnabled', async () => {
        const t = setup(true);
        await appear(t, OWNER, true);
        t.bus.take();
        t.controller.activateToggle();
        t.controller.setEnabled(t.saved[0]);
        assert.deepEqual(t.bus.take(), [['SetEnabled', false]]);
        assert.equal(t.controller.enabled, false);
    });
});

describe('emergency release', () => {
    test('shows Mac keys paused while the preference is on', async () => {
        const t = setup(true);
        await appear(t, OWNER, true);
        await daemonReports(t, false);
        assert.deepEqual(t.controller.toggle, {label: PAUSED_LABEL, checked: false, action: 'reapply'});
        assert.equal(t.controller.enabled, true);
    });

    test('a click resumes with SetEnabled(true) and keeps the preference', async () => {
        const t = setup(true);
        await appear(t, OWNER, true);
        await daemonReports(t, false);
        t.bus.take();
        t.controller.activateToggle();
        assert.deepEqual(t.bus.take(), [['SetEnabled', true], ['SetFocus', TERM]]);
        assert.deepEqual(t.saved, []);
        assert.equal(t.controller.enabled, true);
        await daemonReports(t, true);
        assert.deepEqual(t.controller.toggle, {label: TOGGLE_LABEL, checked: true, action: 'preference'});
    });

    test('a lock and unlock does not undo it', async () => {
        const before = setup(true);
        await appear(before, OWNER, true);
        await daemonReports(before, false);
        before.controller.stop(true);
        assert.deepEqual(before.controller.applied, {owner: OWNER, enabled: true});

        // GNOME re-enables the extension on unlock: a new controller, same daemon.
        const after = setup(true, before.controller.applied);
        await appear(after, OWNER, false);
        assert.deepEqual(after.bus.take(), [['SetFocus', TERM], ['Status']]);
        assert.deepEqual(after.controller.toggle, {label: PAUSED_LABEL, checked: false, action: 'reapply'});
    });

    test('a daemon restart re-applies the preference', async () => {
        const t = setup(true, {owner: OWNER, enabled: true});
        await appear(t, OWNER, false);
        t.controller.daemonVanished();
        t.bus.take();
        await appear(t, ':1.77', true);
        assert.deepEqual(t.bus.take(), [['SetEnabled', true], ['SetFocus', TERM], ['Status']]);
        assert.deepEqual(t.controller.applied, {owner: ':1.77', enabled: true});
    });

    test('a daemon restart while the extension was disabled re-applies it', async () => {
        const t = setup(true, {owner: OWNER, enabled: true});
        await appear(t, ':1.77', true);
        assert.deepEqual(t.bus.take(), [['SetEnabled', true], ['SetFocus', TERM], ['Status']]);
    });

    test('a click after resuming and pausing again resumes again', async () => {
        const t = setup(true);
        await appear(t, OWNER, true);
        await daemonReports(t, false);
        t.controller.activateToggle();
        await daemonReports(t, true);
        await daemonReports(t, false);
        t.bus.take();
        t.controller.activateToggle();
        assert.deepEqual(t.bus.take(), [['SetEnabled', true], ['SetFocus', TERM]]);
    });

    test('a click after stop does nothing', async () => {
        const t = setup(true);
        await appear(t, OWNER, true);
        await daemonReports(t, false);
        t.controller.stop(false);
        t.bus.take();
        t.controller.activateToggle();
        assert.deepEqual(t.bus.take(), []);
        assert.deepEqual(t.saved, []);
    });
});

describe('preference off', () => {
    test('a daemon that reports on is checked; a click sends SetEnabled(false)', async () => {
        const t = setup(false);
        await appear(t, OWNER, true);
        assert.deepEqual(t.controller.toggle, {label: TOGGLE_LABEL, checked: true, action: 'reapply'});
        t.bus.take();
        t.controller.activateToggle();
        assert.deepEqual(t.bus.take(), [['SetEnabled', false]]);
        assert.deepEqual(t.saved, []);
    });

    test('a lock and unlock sends nothing to the same daemon', async () => {
        const before = setup(false);
        await appear(before, OWNER, false);
        before.controller.stop(true);
        const after = setup(false, before.controller.applied);
        after.controller.daemonAppeared(OWNER);
        assert.deepEqual(after.bus.take(), [['Status']]);
    });

    test('a daemon restart re-applies SetEnabled(false)', () => {
        const t = setup(false, {owner: OWNER, enabled: false});
        t.controller.daemonAppeared(':1.77');
        assert.deepEqual(t.bus.take(), [['SetEnabled', false], ['Status']]);
    });
});

describe('applied preference', () => {
    test('is null until a daemon appears', () => {
        assert.equal(setup(true).controller.applied, null);
    });

    test('a preference changed while the extension was disabled is sent', () => {
        const t = setup(false, {owner: OWNER, enabled: true});
        t.controller.daemonAppeared(OWNER);
        assert.deepEqual(t.bus.take(), [['SetEnabled', false], ['Status']]);
        assert.deepEqual(t.controller.applied, {owner: OWNER, enabled: false});
    });

    test('tracks setEnabled while the daemon is present', () => {
        const t = setup(true);
        t.controller.daemonAppeared(OWNER);
        t.controller.setEnabled(false);
        assert.deepEqual(t.controller.applied, {owner: OWNER, enabled: false});
    });

    test('is not changed by setEnabled while the daemon is absent', () => {
        const t = setup(true);
        t.controller.daemonAppeared(OWNER);
        t.controller.daemonVanished();
        t.controller.setEnabled(false);
        assert.deepEqual(t.controller.applied, {owner: OWNER, enabled: true});
    });

    test('is a copy', () => {
        const t = setup(true);
        t.controller.daemonAppeared(OWNER);
        const applied = t.controller.applied!;
        applied.enabled = false;
        applied.owner = ':9.9';
        assert.deepEqual(t.controller.applied, {owner: OWNER, enabled: true});
    });

    test('a passed-in record is not aliased', () => {
        const record = {owner: OWNER, enabled: true};
        const t = setup(true, record);
        t.controller.daemonAppeared(OWNER);
        t.controller.setEnabled(false);
        assert.deepEqual(record, {owner: OWNER, enabled: true});
    });
});
