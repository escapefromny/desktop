// The extension's feature switches at their schema defaults (MR-12):
// every feature switch is on except cabbie's Mac keys. A fresh profile,
// one with no user values, runs each feature from those defaults: the
// window buttons apply cleanly and switching them off gives every byte
// back, and cabbie is told SetEnabled(false) and gets no focus.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

import {CabbieController} from '../src/cabbie/controller.js';
import type {FocusTuple} from '../src/cabbie/focus.js';
import {KEYS_ENABLED_KEY} from '../src/launch-keys/model.js';
import {apply} from '../src/window-buttons/apply.js';
import {start} from '../src/window-buttons/lifecycle.js';
import {OUR_LAYOUT} from '../src/window-buttons/layout.js';
import {ENABLED_KEY as WINDOW_BUTTONS_KEY} from '../src/window-buttons/shipped.js';
import {FakeBus, FakeTimer, flush} from './fakes.js';
import {DEFAULT_LAYOUT, EXT, FakeIo, FakeSettings, OVERRIDES} from './window-buttons-fakes.js';

const SCHEMA = readFileSync('schemas/org.gnome.shell.extensions.escapefromny.gschema.xml', 'utf8');
const KEYBOARD_KEY = 'keyboard-enabled';

/** Every boolean key's schema default, by name. */
function booleanDefaults(): Map<string, boolean> {
    const out = new Map<string, boolean>();
    for (const m of SCHEMA.matchAll(/<key name="([\w-]+)" type="b">\s*<default>(\w+)<\/default>/g)) {
        assert.ok(m[2] === 'true' || m[2] === 'false', `${m[1]}: default ${m[2]}`);
        out.set(m[1], m[2] === 'true');
    }
    return out;
}

/** Settings as a profile with no user values reads them: the schema defaults. */
function freshProfile(): FakeSettings {
    const settings = new FakeSettings();
    for (const [key, value] of booleanDefaults()) settings.values.set(key, value);
    return settings;
}

describe('feature switches: schema defaults (MR-12)', () => {
    test('every *-enabled switch is on except Mac keys', () => {
        const switches = Object.fromEntries([...booleanDefaults()].filter(([k]) => k.endsWith('-enabled')));
        assert.deepEqual(switches, {
            'menubar-enabled': true,
            'keyboard-enabled': false,
            'window-buttons-enabled': true,
            'dock-enabled': true,
            'keys-enabled': true,
        });
    });

    test('the keys the features read are the ones asserted', () => {
        assert.equal(WINDOW_BUTTONS_KEY, 'window-buttons-enabled');
        assert.equal(KEYS_ENABLED_KEY, 'keys-enabled');
        assert.match(readFileSync('src/cabbie/index.ts', 'utf8'), /const ENABLED_KEY = 'keyboard-enabled';/);
    });

    test('no switch description states a default that could go stale', () => {
        for (const key of ['menubar-enabled', 'dock-enabled', 'window-buttons-enabled', 'keyboard-enabled', 'keys-enabled']) {
            const body = SCHEMA.slice(SCHEMA.indexOf(`<key name="${key}"`));
            const text = body.slice(0, body.indexOf('</key>')).replace(/<default>.*<\/default>/, '');
            assert.doesNotMatch(text, /\bby default\b|\bdefaults? (?:to )?(?:on|off|true|false)\b/i, key);
        }
    });
});

describe('a fresh profile', () => {
    for (const flatpak of [true, false]) {
        test(`applies the window buttons as apply() does for a fresh home, and off gives every byte back (flatpak ${flatpak ? 'installed' : 'absent'})`, () => {
            const expected = new FakeIo();
            expected.flatpak = flatpak;
            assert.deepEqual(apply(expected, EXT), {errors: []});

            const io = new FakeIo();
            io.flatpak = flatpak;
            const pristine = io.snapshot();
            const settings = freshProfile();
            const logs: string[] = [];
            const stop = start(settings, () => io, EXT, m => logs.push(m));
            assert.equal(io.snapshot(), expected.snapshot());
            assert.equal(io.layout, OUR_LAYOUT);
            assert.equal(io.has(OVERRIDES), flatpak);

            settings.set(WINDOW_BUTTONS_KEY, false);
            assert.equal(io.snapshot(), pristine);
            assert.equal(io.layout, DEFAULT_LAYOUT);
            stop();
            assert.deepEqual(logs, []);
        });
    }

    test('tells a running cabbie SetEnabled(false) and pushes it no focus', async () => {
        const settings = freshProfile();
        const bus = new FakeBus();
        const term: FocusTuple = ['org.gnome.Ptyxis', 'org.gnome.Ptyxis', 'bash'];
        const controller = new CabbieController({
            bus,
            timer: new FakeTimer(),
            readWindowFocus: () => term,
            onChanged: () => {},
            savePreference: e => { throw new Error(`nothing is saved (${e})`); },
        }, settings.get_boolean(KEYBOARD_KEY), null);
        controller.daemonAppeared(':1.42');
        assert.deepEqual(bus.take(), [['SetEnabled', false], ['Status']]);
        bus.statusReplies.at(-1)!.resolve({enabled: false, features: {}});
        await flush();
        controller.focusChanged();
        controller.setOverview(true);
        await flush();
        assert.deepEqual(bus.take().filter(([name]) => name === 'SetFocus'), []);
    });
});
