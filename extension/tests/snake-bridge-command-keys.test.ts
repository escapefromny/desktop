// The extension's command keybindings (R3-1): added while the snake bridge
// is enabled, removed on disable, each running its act on the focused window.

import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {describe, test} from 'node:test';

import {COMMAND_KEYS, CommandKeys, runOnFocused, type KeybindingShell} from '../src/snake-bridge/command-keys.js';
import type {WindowAct} from '../src/snake-bridge/window-acts.js';
import {FakeApp, FakeWin, FakeWinEnv} from './fakes.js';

class FakeWm implements KeybindingShell {
    log: string[] = [];
    handlers = new Map<string, () => void>();
    failAdd = new Set<string>();
    failRemove = new Set<string>();

    addKeybinding(name: string, handler: () => void): void {
        if (this.failAdd.has(name)) throw new Error(`no ${name}`);
        this.handlers.set(name, handler);
        this.log.push(`add ${name}`);
    }

    removeKeybinding(name: string): void {
        if (this.failRemove.has(name)) throw new Error(`cannot remove ${name}`);
        if (!this.handlers.delete(name)) throw new Error(`${name} removed but not added`);
        this.log.push(`remove ${name}`);
    }
}

function setup() {
    const wm = new FakeWm();
    const ran: WindowAct[] = [];
    const logged: string[] = [];
    const keys = new CommandKeys(wm, act => ran.push(act), m => logged.push(m));
    return {wm, ran, logged, keys};
}

const NAMES = ['quit-app', 'hide-app', 'hide-others'];

describe('CommandKeys lifecycle', () => {
    test('start adds the three bindings and stop removes them all', () => {
        const {wm, keys} = setup();
        keys.start();
        assert.deepEqual(wm.log, NAMES.map(n => `add ${n}`));
        assert.deepEqual(keys.added, NAMES);
        keys.stop();
        assert.deepEqual(wm.log.slice(3), NAMES.map(n => `remove ${n}`));
        assert.equal(wm.handlers.size, 0);
        assert.deepEqual(keys.added, []);
    });

    test('start and stop are idempotent; stop before start is a no-op', () => {
        const {wm, logged, keys} = setup();
        keys.stop();
        assert.deepEqual(wm.log, []);
        keys.start();
        keys.start();
        keys.stop();
        keys.stop();
        assert.deepEqual(wm.log, [...NAMES.map(n => `add ${n}`), ...NAMES.map(n => `remove ${n}`)]);
        assert.deepEqual(logged, []);
    });

    test('re-enable adds them again, and the new handlers run', () => {
        const {wm, ran, keys} = setup();
        keys.start();
        keys.stop();
        keys.start();
        assert.deepEqual(wm.log.slice(6), NAMES.map(n => `add ${n}`));
        wm.handlers.get('hide-app')!();
        assert.deepEqual(ran, [{kind: 'hide-app'}]);
    });

    test('a failing add or remove is logged and does not stop the others', () => {
        const {wm, logged, keys} = setup();
        wm.failAdd.add('hide-app');
        keys.start();
        assert.deepEqual(keys.added, ['quit-app', 'hide-others']);
        assert.ok(/hide-app/.test(logged[0]), logged[0]);

        wm.failRemove.add('quit-app');
        keys.stop();
        assert.deepEqual(wm.log, ['add quit-app', 'add hide-others', 'remove hide-others']);
        assert.ok(/quit-app/.test(logged[1]), logged[1]);
        assert.deepEqual(keys.added, []);
    });
});

describe('CommandKeys dispatch and runOnFocused', () => {
    test('COMMAND_KEYS pairs each key with the act of the same name', () => {
        assert.deepEqual(COMMAND_KEYS.map(c => [c.key, c.act.kind]), NAMES.map(n => [n, n]));
    });

    for (const name of NAMES) {
        test(`${name} runs the ${name} act`, () => {
            const {wm, ran, keys} = setup();
            keys.start();
            wm.handlers.get(name)!();
            assert.deepEqual(ran, [{kind: name}]);
        });
    }

    function desk() {
        const focused = new FakeWin('focused');
        const sibling = new FakeWin('sibling');
        const other = new FakeWin('other');
        const env = new FakeWinEnv([focused, sibling]);
        env.all = [focused, sibling, other];
        return {focused, sibling, other, env};
    }

    test('hide-app, hide-others, quit-app act on focused window; null focused is a no-op', () => {
        const a = desk();
        runOnFocused({kind: 'hide-app'}, a.focused, a.env);
        assert.deepEqual([a.focused.calls, a.sibling.calls, a.other.calls], [['minimize'], ['minimize'], []]);

        const b = desk();
        runOnFocused({kind: 'hide-others'}, b.focused, b.env);
        assert.deepEqual([b.focused.calls, b.sibling.calls, b.other.calls], [[], [], ['minimize']]);

        const c = desk();
        const app = new FakeApp();
        c.env.apps.set(c.focused, app);
        runOnFocused({kind: 'quit-app'}, c.focused, c.env);
        assert.deepEqual(app.calls, ['request_quit']);

        const d = desk();
        for (const name of NAMES) runOnFocused({kind: name} as WindowAct, null, d.env);
        assert.deepEqual([d.focused.calls, d.sibling.calls, d.other.calls], [[], [], []]);
    });
});

describe('schema defaults for command keys', () => {
    const xml = readFileSync('schemas/org.gnome.shell.extensions.escapefromny.gschema.xml', 'utf8');

    function defaultOf(name: string): string {
        const key = new RegExp(`<key name="${name}" type="as">\\s*<default>([^<]*)</default>`).exec(xml);
        assert.ok(key, `${name} is a type "as" key with a default`);
        return key[1].replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&');
    }

    function only(text: string): string {
        const m = /^\[\s*'([^']*)'\s*\]$/.exec(text.trim());
        assert.ok(m, `${text} is a one-entry string array`);
        return m[1];
    }

    const expected: Record<string, string> = {
        'quit-app': '<Control><Alt><Super>q',
        'hide-app': '<Control><Alt><Super>h',
        'hide-others': '<Control><Shift><Alt><Super>h',
    };

    for (const name of NAMES) {
        test(`${name} defaults to ${expected[name]}`, () => {
            assert.equal(only(defaultOf(name)), expected[name]);
        });
    }

    test('menubar-enabled defaults to true', () => {
        assert.match(xml, /<key name="menubar-enabled" type="b">\s*<default>true<\/default>/);
    });
});
