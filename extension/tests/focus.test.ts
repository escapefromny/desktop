import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {
    deriveAppId,
    deriveFocus,
    effectiveFocus,
    NO_SOURCE_FOCUS,
    sameFocus,
    SHELL_FOCUS,
    type FocusTuple,
    type WindowFacts,
} from '../src/cabbie/focus.js';

const none: WindowFacts = {
    sandboxedAppId: null,
    gtkApplicationId: null,
    trackerAppId: null,
    wmClass: null,
    title: null,
};

describe('deriveAppId', () => {
    test('prefers the sandboxed app id over everything else', () => {
        assert.equal(
            deriveAppId({
                ...none,
                sandboxedAppId: 'org.mozilla.firefox',
                gtkApplicationId: 'org.other.App',
                trackerAppId: 'firefox.desktop',
                wmClass: 'firefox',
            }),
            'org.mozilla.firefox',
        );
    });

    test('uses the GTK application id when not sandboxed', () => {
        assert.equal(
            deriveAppId({
                ...none,
                gtkApplicationId: 'org.gnome.Ptyxis',
                trackerAppId: 'org.gnome.Ptyxis.Devel.desktop',
                wmClass: 'ptyxis',
            }),
            'org.gnome.Ptyxis',
        );
    });

    test('uses the window tracker app without its .desktop suffix', () => {
        assert.equal(
            deriveAppId({...none, trackerAppId: 'code.desktop', wmClass: 'Code'}),
            'code',
        );
    });

    test('keeps a tracker id that has no .desktop suffix', () => {
        assert.equal(deriveAppId({...none, trackerAppId: 'steam', wmClass: 'x'}), 'steam');
    });

    test('skips the tracker synthetic window: id and falls back to WM class', () => {
        assert.equal(
            deriveAppId({...none, trackerAppId: 'window:42', wmClass: 'xterm'}),
            'xterm',
        );
    });

    test('skips a tracker id that is only the .desktop suffix', () => {
        assert.equal(deriveAppId({...none, trackerAppId: '.desktop', wmClass: 'w'}), 'w');
    });

    test('treats empty strings as absent', () => {
        assert.equal(
            deriveAppId({
                ...none,
                sandboxedAppId: '',
                gtkApplicationId: '',
                trackerAppId: '',
                wmClass: 'kitty',
            }),
            'kitty',
        );
    });

    test('is empty when the window carries nothing', () => {
        assert.equal(deriveAppId(none), '');
    });
});

describe('deriveFocus', () => {
    test('builds (app_id, wm_class, title)', () => {
        assert.deepEqual(
            deriveFocus({
                ...none,
                gtkApplicationId: 'org.mozilla.Thunderbird',
                wmClass: 'thunderbird',
                title: 'Write: (no subject)',
            }),
            ['org.mozilla.Thunderbird', 'thunderbird', 'Write: (no subject)'],
        );
    });

    test('maps missing WM class and title to empty strings', () => {
        assert.deepEqual(deriveFocus({...none, gtkApplicationId: 'a'}), ['a', '', '']);
    });
});

describe('effectiveFocus', () => {
    const win: FocusTuple = ['org.gnome.Ptyxis', 'org.gnome.Ptyxis', 'bash'];

    test('is the gnome-shell tuple from the spec', () => {
        assert.deepEqual(SHELL_FOCUS, ['org.gnome.Shell', 'gnome-shell', '']);
    });

    test('the no-source tuple is empty, as the daemon starts', () => {
        assert.deepEqual(NO_SOURCE_FOCUS, ['', '', '']);
        assert.equal(sameFocus(NO_SOURCE_FOCUS, SHELL_FOCUS), false);
    });

    test('is the window while the shell does not own the keyboard', () => {
        assert.deepEqual(effectiveFocus(false, win), win);
    });

    test('is gnome-shell while the shell owns the keyboard', () => {
        assert.deepEqual(effectiveFocus(true, win), SHELL_FOCUS);
    });

    test('is gnome-shell when no window has focus', () => {
        assert.deepEqual(effectiveFocus(false, null), SHELL_FOCUS);
    });
});

describe('sameFocus', () => {
    test('compares every field', () => {
        assert.equal(sameFocus(['a', 'b', 'c'], ['a', 'b', 'c']), true);
        assert.equal(sameFocus(['a', 'b', 'c'], ['x', 'b', 'c']), false);
        assert.equal(sameFocus(['a', 'b', 'c'], ['a', 'x', 'c']), false);
        assert.equal(sameFocus(['a', 'b', 'c'], ['a', 'b', 'x']), false);
    });

    test('handles null', () => {
        assert.equal(sameFocus(null, null), true);
        assert.equal(sameFocus(null, ['a', 'b', 'c']), false);
        assert.equal(sameFocus(['a', 'b', 'c'], null), false);
    });
});
