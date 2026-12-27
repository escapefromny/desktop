// The Mission Control and Launchpad keybindings follow `keys-enabled`
// (DK-65): added while it is on, removed when it goes off and on stop, a
// rebind left to Mutter, only names this added ever removed, failures
// logged without stopping the rest.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {LAUNCHPAD_KEY, LaunchKeys, MISSION_CONTROL_KEY, type LaunchKey, type LaunchKeysPort} from '../src/launch-keys/model.js';

const NAMES = [MISSION_CONTROL_KEY, LAUNCHPAD_KEY];

/** The shell and the setting, recording every call. */
class FakePort implements LaunchKeysPort {
    on: boolean;
    calls: string[] = [];
    logged: string[] = [];
    pressed: LaunchKey[] = [];
    handlers = new Map<string, () => void>();
    listeners: (() => void)[] = [];
    taken = new Set<string>();
    failAdd = new Set<string>();
    failRemove = new Set<string>();
    failPress = false;

    constructor(on: boolean) {
        this.on = on;
    }

    enabled(): boolean {
        return this.on;
    }

    onEnabledChanged(handler: () => void): () => void {
        this.listeners.push(handler);
        this.calls.push('follow');
        return () => {
            this.listeners = this.listeners.filter(h => h !== handler);
            this.calls.push('unfollow');
        };
    }

    /** Sets the key and emits `changed` as GSettings does (also for a write of the same value). */
    set(on: boolean): void {
        this.on = on;
        for (const h of [...this.listeners]) h();
    }

    addKeybinding(name: string, handler: () => void): boolean {
        if (this.failAdd.has(name)) throw new Error(`no ${name}`);
        if (this.taken.has(name) || this.handlers.has(name)) return false;
        this.handlers.set(name, handler);
        this.calls.push(`add ${name}`);
        return true;
    }

    removeKeybinding(name: string): void {
        if (this.failRemove.has(name)) throw new Error(`cannot remove ${name}`);
        if (!this.handlers.delete(name)) throw new Error(`${name} removed but not added`);
        this.calls.push(`remove ${name}`);
    }

    press(key: LaunchKey): void {
        if (this.failPress) throw new Error('boom');
        this.pressed.push(key);
    }

    cancelPending(): void {
        this.calls.push('cancel');
    }

    log(message: string): void {
        this.logged.push(message);
    }

    take(): string[] {
        const c = this.calls;
        this.calls = [];
        return c;
    }
}

function setup(on: boolean) {
    const port = new FakePort(on);
    const keys = new LaunchKeys(port);
    return {port, keys};
}

describe('LaunchKeys: on and off', () => {
    test('started with keys-enabled on: follows the setting and adds both, Mission Control first', () => {
        const {port, keys} = setup(true);
        keys.start();
        assert.deepEqual(port.take(), ['follow', ...NAMES.map(n => `add ${n}`)]);
        assert.deepEqual(keys.added, NAMES);
        assert.equal(keys.started, true);
    });

    test('started with keys-enabled off: follows the setting, adds nothing', () => {
        const {port, keys} = setup(false);
        keys.start();
        assert.deepEqual(port.take(), ['follow']);
        assert.deepEqual(keys.added, []);
    });

    test('turned on, off and on again live', () => {
        const {port, keys} = setup(false);
        keys.start();
        port.take();
        port.set(true);
        assert.deepEqual(port.take(), NAMES.map(n => `add ${n}`));
        port.set(false);
        assert.deepEqual(port.take(), [...NAMES.map(n => `remove ${n}`), 'cancel']);
        assert.equal(port.handlers.size, 0);
        assert.deepEqual(keys.added, []);
        port.set(true);
        assert.deepEqual(port.take(), NAMES.map(n => `add ${n}`));
        assert.deepEqual(keys.added, NAMES);
    });

    test('the same value written again changes nothing', () => {
        const {port, keys} = setup(true);
        keys.start();
        port.take();
        port.set(true);
        assert.deepEqual(port.take(), []);
        port.set(false);
        port.take();
        port.set(false);
        assert.deepEqual(port.take(), [], 'nothing removed or cancelled twice');
    });

    test('a rebind is left to Mutter: nothing re-added or removed', () => {
        // Only keys-enabled is followed; a changed key-launchpad never reaches LaunchKeys.
        const {port, keys} = setup(true);
        keys.start();
        port.take();
        assert.equal(port.listeners.length, 1);
        for (const h of port.listeners) h();
        assert.deepEqual(port.take(), []);
        assert.deepEqual(keys.added, NAMES);
    });

    test('stop removes both, drops a pending app grid and stops following', () => {
        const {port, keys} = setup(true);
        keys.start();
        port.take();
        keys.stop();
        assert.deepEqual(port.take(), ['unfollow', ...NAMES.map(n => `remove ${n}`), 'cancel']);
        assert.equal(port.listeners.length, 0);
        assert.equal(keys.started, false);
        assert.deepEqual(keys.added, []);
    });

    test('stop with keys-enabled off removes nothing but still drops a pending app grid', () => {
        const {port, keys} = setup(false);
        keys.start();
        port.take();
        keys.stop();
        assert.deepEqual(port.take(), ['unfollow', 'cancel']);
    });

    test('stop twice, start twice, start after stop', () => {
        const {port, keys} = setup(true);
        keys.start();
        keys.start();
        assert.deepEqual(port.take(), ['follow', ...NAMES.map(n => `add ${n}`)]);
        keys.stop();
        port.take();
        keys.stop();
        assert.deepEqual(port.take(), ['cancel']);
        keys.start();
        assert.deepEqual(port.take(), ['follow', ...NAMES.map(n => `add ${n}`)]);
    });

    test('stop before start is harmless', () => {
        const {port, keys} = setup(true);
        keys.stop();
        assert.deepEqual(port.take(), ['cancel']);
    });
});

describe('LaunchKeys: what the bindings do', () => {
    test('each binding presses its own key', () => {
        const {port, keys} = setup(true);
        keys.start();
        port.handlers.get(MISSION_CONTROL_KEY)!();
        port.handlers.get(LAUNCHPAD_KEY)!();
        port.handlers.get(LAUNCHPAD_KEY)!();
        assert.deepEqual(port.pressed, ['mission-control', 'launchpad', 'launchpad']);
    });

    test('a press that throws is logged and the next one still runs', () => {
        const {port, keys} = setup(true);
        keys.start();
        port.failPress = true;
        port.handlers.get(LAUNCHPAD_KEY)!();
        assert.deepEqual(port.logged, ['the launchpad key failed: Error: boom']);
        port.failPress = false;
        port.handlers.get(LAUNCHPAD_KEY)!();
        assert.deepEqual(port.pressed, ['launchpad']);
    });
});

describe('LaunchKeys: failures', () => {
    test('a name the shell did not add is logged, not recorded, and never removed', () => {
        const {port, keys} = setup(true);
        port.taken.add(MISSION_CONTROL_KEY);
        keys.start();
        assert.deepEqual(keys.added, [LAUNCHPAD_KEY]);
        assert.deepEqual(port.logged, ['the key-mission-control keybinding was not added (the name is taken)']);
        port.take();
        keys.stop();
        assert.deepEqual(port.take(), ['unfollow', `remove ${LAUNCHPAD_KEY}`, 'cancel']);
    });

    test('an add that throws is logged and the other key is still added; turned on again, it is retried', () => {
        const {port, keys} = setup(true);
        port.failAdd.add(MISSION_CONTROL_KEY);
        keys.start();
        assert.deepEqual(keys.added, [LAUNCHPAD_KEY]);
        assert.deepEqual(port.logged, ['adding the key-mission-control keybinding failed: Error: no key-mission-control']);
        port.failAdd.clear();
        port.take();
        port.set(true);
        assert.deepEqual(port.take(), [`add ${MISSION_CONTROL_KEY}`]);
        assert.deepEqual(keys.added, [LAUNCHPAD_KEY, MISSION_CONTROL_KEY]);
    });

    test('a remove that throws is logged and the other key is still removed', () => {
        const {port, keys} = setup(true);
        keys.start();
        port.take();
        port.failRemove.add(MISSION_CONTROL_KEY);
        port.set(false);
        assert.deepEqual(port.take(), [`remove ${LAUNCHPAD_KEY}`, 'cancel']);
        assert.deepEqual(port.logged, ['removing the key-mission-control keybinding failed: Error: cannot remove key-mission-control']);
        assert.deepEqual(keys.added, []);
    });
});
