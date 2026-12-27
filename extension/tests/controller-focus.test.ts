// CabbieController: focus pushing, debounce, overview, lock and stop.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {CabbieController, FOCUS_DEBOUNCE_MS} from '../src/cabbie/controller.js';
import {SHELL_FOCUS, type FocusTuple} from '../src/cabbie/focus.js';
import {FakeBus, FakeTimer} from './fakes.js';

const TERM: FocusTuple = ['org.gnome.Ptyxis', 'org.gnome.Ptyxis', 'bash'];
const MAIL: FocusTuple = ['org.mozilla.Thunderbird', 'thunderbird', 'Inbox'];
const COMPOSE: FocusTuple = ['org.mozilla.Thunderbird', 'thunderbird', 'Write: hi'];
/** keys.md's "no focus source": the daemon's state before any SetFocus. */
const NO_SOURCE: FocusTuple = ['', '', ''];

/** A controller with the daemon up and the bus log cleared. */
function running(enabled = true) {
    const timer = new FakeTimer();
    const bus = new FakeBus();
    let focus: FocusTuple | null = TERM;
    const controller = new CabbieController(
        {bus, timer, readWindowFocus: () => focus, onChanged: () => {}, savePreference: () => {}},
        enabled,
    );
    controller.daemonAppeared(':1.5');
    bus.take();
    return {
        timer,
        bus,
        controller,
        focus(next: FocusTuple | null) {
            focus = next;
            controller.focusChanged();
        },
    };
}

describe('focus pushing', () => {
    test('debounces to 50 ms', () => {
        assert.equal(FOCUS_DEBOUNCE_MS, 50);
        const t = running();
        t.focus(MAIL);
        t.timer.advance(49);
        assert.deepEqual(t.bus.take(), []);
        t.timer.advance(1);
        assert.deepEqual(t.bus.take(), [['SetFocus', MAIL]]);
    });

    test('a burst of focus and title changes pushes only the last tuple', () => {
        const t = running();
        t.focus(MAIL);
        t.timer.advance(20);
        t.focus(COMPOSE);
        t.timer.advance(20);
        t.focus(MAIL);
        t.timer.advance(20);
        t.focus(COMPOSE);
        t.timer.advance(50);
        assert.deepEqual(t.bus.take(), [['SetFocus', COMPOSE]]);
    });

    test('reads the window when the timer fires, not when it was armed', () => {
        const t = running();
        let current: FocusTuple = MAIL;
        const bus = new FakeBus();
        const c = new CabbieController(
            {
                bus,
                timer: t.timer,
                readWindowFocus: () => current,
                onChanged: () => {},
                savePreference: () => {},
            },
            true,
        );
        c.daemonAppeared(':1.5');
        bus.take();
        current = COMPOSE;
        c.focusChanged();
        current = TERM;
        t.timer.advance(50);
        assert.deepEqual(bus.take(), [['SetFocus', TERM]]);
    });

    test('does not repeat an unchanged tuple', () => {
        const t = running();
        t.focus(TERM);
        t.timer.advance(50);
        assert.deepEqual(t.bus.take(), []);
    });

    test('pushes gnome-shell when no window has focus', () => {
        const t = running();
        t.focus(null);
        t.timer.advance(50);
        assert.deepEqual(t.bus.take(), [['SetFocus', SHELL_FOCUS]]);
    });

    test('pushes nothing while the daemon is absent', () => {
        const timer = new FakeTimer();
        const bus = new FakeBus();
        const c = new CabbieController(
            {bus, timer, readWindowFocus: () => TERM, onChanged: () => {}, savePreference: () => {}},
            true,
        );
        c.focusChanged();
        c.setOverview(true);
        c.setLocked(true);
        timer.advance(1000);
        assert.deepEqual(bus.take(), []);
        assert.equal(timer.pendingCount, 0);
    });
});

describe('overview and lock', () => {
    test('overview pushes gnome-shell at once and the window when it ends', () => {
        const t = running();
        t.controller.setOverview(true);
        assert.deepEqual(t.bus.take(), [['SetFocus', SHELL_FOCUS]]);
        t.controller.setOverview(false);
        assert.deepEqual(t.bus.take(), [['SetFocus', TERM]]);
    });

    test('lock pushes gnome-shell at once and the window when it ends', () => {
        const t = running();
        t.controller.setLocked(true);
        assert.deepEqual(t.bus.take(), [['SetFocus', SHELL_FOCUS]]);
        t.controller.setLocked(false);
        assert.deepEqual(t.bus.take(), [['SetFocus', TERM]]);
    });

    test('focus changes in the overview keep gnome-shell', () => {
        const t = running();
        t.controller.setOverview(true);
        t.bus.take();
        t.focus(MAIL);
        t.timer.advance(50);
        assert.deepEqual(t.bus.take(), []);
        t.controller.setOverview(false);
        assert.deepEqual(t.bus.take(), [['SetFocus', MAIL]]);
    });

    test('overview cancels a pending window push', () => {
        const t = running();
        t.focus(MAIL);
        t.controller.setOverview(true);
        assert.equal(t.timer.pendingCount, 0);
        assert.deepEqual(t.bus.take(), [['SetFocus', SHELL_FOCUS]]);
    });

    test('gnome-shell holds until both overview and lock end', () => {
        const t = running();
        t.controller.setOverview(true);
        t.controller.setLocked(true);
        t.controller.setOverview(false);
        assert.deepEqual(t.bus.take(), [['SetFocus', SHELL_FOCUS]]);
        t.controller.setLocked(false);
        assert.deepEqual(t.bus.take(), [['SetFocus', TERM]]);
    });

    test('repeated state reports are ignored', () => {
        const t = running();
        t.controller.setOverview(false);
        t.controller.setLocked(false);
        t.controller.setOverview(true);
        t.controller.setOverview(true);
        assert.deepEqual(t.bus.take(), [['SetFocus', SHELL_FOCUS]]);
    });
});

describe('stop', () => {
    test('pushes gnome-shell when stopping for a lock', () => {
        const t = running();
        t.focus(MAIL);
        t.controller.stop(true);
        assert.deepEqual(t.bus.take(), [['SetFocus', SHELL_FOCUS]]);
        assert.equal(t.timer.pendingCount, 0);
    });

    test('does not repeat gnome-shell if the lock was already pushed', () => {
        const t = running();
        t.controller.setLocked(true);
        t.bus.take();
        t.controller.stop(true);
        assert.deepEqual(t.bus.take(), []);
    });

    test('does not repeat gnome-shell for a lock from the overview', () => {
        const t = running();
        t.controller.setOverview(true);
        t.bus.take();
        t.controller.stop(true);
        assert.deepEqual(t.bus.take(), []);
    });

    // keys.md §Errors and edge cases: with the extension off there is no
    // focus source, so cabbie must fall back to gui with an empty app.
    test('pushes the no-source tuple when stopping without a lock', () => {
        const t = running();
        t.focus(MAIL);
        t.controller.stop(false);
        t.timer.advance(1000);
        assert.deepEqual(t.bus.take(), [['SetFocus', NO_SOURCE]]);
        assert.equal(t.timer.pendingCount, 0);
    });

    test('pushes the no-source tuple without a lock from the overview', () => {
        const t = running();
        t.controller.setOverview(true);
        t.bus.take();
        t.controller.stop(false);
        assert.deepEqual(t.bus.take(), [['SetFocus', NO_SOURCE]]);
    });

    test('pushes the no-source tuple without a lock after a resume re-push', () => {
        const t = running();
        t.controller.setEnabled(false);
        t.controller.setEnabled(true);
        t.bus.take();
        t.controller.stop(false);
        assert.deepEqual(t.bus.take(), [['SetFocus', NO_SOURCE]]);
    });

    test('pushes nothing for a lock while Mac keys is off', () => {
        const t = running(false);
        t.controller.stop(true);
        assert.deepEqual(t.bus.take(), []);
    });

    test('pushes nothing without a lock while Mac keys is off', () => {
        const t = running(false);
        t.controller.stop(false);
        assert.deepEqual(t.bus.take(), []);
    });

    test('pushes nothing either way once the daemon has gone', () => {
        for (const locked of [true, false]) {
            const t = running();
            t.controller.daemonVanished();
            t.bus.take();
            t.controller.stop(locked);
            assert.deepEqual(t.bus.take(), [], `locked=${locked}`);
        }
    });

    test('pushes nothing either way before the daemon has appeared', () => {
        for (const locked of [true, false]) {
            const bus = new FakeBus();
            const controller = new CabbieController(
                {
                    bus,
                    timer: new FakeTimer(),
                    readWindowFocus: () => TERM,
                    onChanged: () => {},
                    savePreference: () => {},
                },
                true,
            );
            controller.stop(locked);
            assert.deepEqual(bus.take(), [], `locked=${locked}`);
        }
    });

    test('a second stop sends nothing more', () => {
        const t = running();
        t.controller.stop(false);
        t.bus.take();
        t.controller.stop(false);
        t.controller.stop(true);
        assert.deepEqual(t.bus.take(), []);
    });

    test('everything is inert afterwards', () => {
        const t = running();
        t.controller.stop(false);
        t.bus.take();
        t.focus(MAIL);
        t.controller.setOverview(true);
        t.controller.setEnabled(false);
        t.controller.daemonVanished();
        t.controller.daemonAppeared(':1.5');
        t.controller.statusChanged();
        t.controller.setFeature('user_a', false);
        t.controller.setSetting('option_chars', 'off');
        t.controller.stop(true);
        t.timer.advance(1000);
        assert.deepEqual(t.bus.take(), []);
        assert.equal(t.controller.model, null);
    });
});
