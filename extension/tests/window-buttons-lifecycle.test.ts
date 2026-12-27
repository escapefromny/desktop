import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {start} from '../src/window-buttons/lifecycle.js';
import {IMPORT_LINE} from '../src/window-buttons/gtk-css.js';
import {OUR_LAYOUT} from '../src/window-buttons/layout.js';
import {CONFIG, DEFAULT_LAYOUT, EXT, FakeIo, FakeSettings, STATE_PATH} from './window-buttons-fakes.js';

const KEY = 'window-buttons-enabled';
const CSS4 = `${CONFIG}/gtk-4.0/gtk.css`;

function setup(on: boolean) {
    const io = new FakeIo();
    const settings = new FakeSettings();
    settings.values.set(KEY, on);
    const logs: string[] = [];
    let made = 0;
    const run = () => start(settings, () => {
        made++;
        return io;
    }, EXT, m => logs.push(m));
    return {io, settings, logs, run, made: () => made};
}

describe('window buttons lifecycle', () => {
    test('enable with the setting on applies', () => {
        const {io, run} = setup(true);
        run();
        assert.equal(io.text(CSS4), IMPORT_LINE + '\n');
        assert.equal(io.layout, OUR_LAYOUT);
    });

    test('enable with the setting off and no state touches nothing', () => {
        const {io, run} = setup(false);
        const before = io.snapshot();
        run();
        assert.equal(io.snapshot(), before);
        assert.deepEqual(io.ops, []);
    });

    test('enable with the setting off and a state present removes (turned off while disabled)', () => {
        const {io, settings, run} = setup(true);
        const stop = run();
        stop();
        settings.values.set(KEY, false);
        run();
        assert.equal(io.has(CSS4), false);
        assert.equal(io.layout, DEFAULT_LAYOUT);
        assert.equal(io.has(STATE_PATH), false);
        assert.ok(io.logs.some(l => l.includes('turned off while the extension was disabled')));
    });

    test('the setting turning on applies and turning off removes', () => {
        const {io, settings, run} = setup(false);
        run();
        settings.set(KEY, true);
        assert.equal(io.text(CSS4), IMPORT_LINE + '\n');
        settings.set(KEY, false);
        assert.equal(io.has(CSS4), false);
        assert.equal(io.layout, DEFAULT_LAYOUT);
    });

    test('stopping (extension disable) only disconnects: nothing is removed', () => {
        const {io, settings, run} = setup(true);
        const stop = run();
        const before = io.snapshot();
        io.ops = [];
        stop();
        assert.equal(settings.handlers.size, 0);
        assert.deepEqual(io.ops, []);
        assert.equal(io.snapshot(), before);
        assert.equal(io.layout, OUR_LAYOUT);
        settings.set(KEY, false);
        assert.equal(io.text(CSS4), IMPORT_LINE + '\n');
        stop();
    });

    test('the Io is made once and reused', () => {
        const {settings, run, made} = setup(true);
        run();
        settings.set(KEY, false);
        settings.set(KEY, true);
        assert.equal(made(), 1);
    });

    test('nothing throws out of enable or the handler', () => {
        const io = new FakeIo();
        io.failures.add('lstat');
        io.failures.add('read');
        const settings = new FakeSettings();
        settings.values.set(KEY, false);
        const logs: string[] = [];
        assert.doesNotThrow(() => start(settings, () => io, EXT, m => logs.push(m)));
        assert.ok(logs.some(l => l.startsWith('[escapefromny] window buttons: reconcile failed')));
        assert.doesNotThrow(() => settings.set(KEY, true));
        assert.doesNotThrow(() => settings.set(KEY, false));
    });

    test('an Io that cannot be made is logged, and retried on the next change', () => {
        const settings = new FakeSettings();
        settings.values.set(KEY, true);
        const logs: string[] = [];
        let attempts = 0;
        start(settings, () => {
            attempts++;
            throw new Error('no Gio');
        }, EXT, m => logs.push(m));
        assert.match(logs[0], /^\[escapefromny\] window buttons: reconcile failed: Error: no Gio$/);
        assert.doesNotThrow(() => settings.set(KEY, false));
        assert.equal(attempts, 2);
        assert.match(logs[1], /setting change failed/);
    });

    test('a settings read that throws is logged', () => {
        const {settings, run, logs} = setup(true);
        settings.failGet = true;
        assert.doesNotThrow(run);
        assert.match(logs[0], /reconcile failed/);
    });

    test('a connect that throws is logged and stop is still safe', () => {
        const {settings, run, logs} = setup(true);
        settings.failConnect = true;
        let stop: () => void = () => {};
        assert.doesNotThrow(() => { stop = run(); });
        assert.ok(logs.some(l => l.includes('watching the setting failed')));
        assert.doesNotThrow(stop);
    });

    test('a disconnect that throws is logged', () => {
        const {settings, run, logs} = setup(true);
        const stop = run();
        settings.handlers.clear();
        assert.doesNotThrow(stop);
        assert.ok(logs.some(l => l.includes('disconnect failed')));
    });
});
