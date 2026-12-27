// The "Mac keys" Quick Settings tile's view and menu model (tile.ts), and
// the toggle keybinding setting's text helpers (shortcut.ts).

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {shortcutText, shortcutValue, TOGGLE_SHORTCUT_KEY} from '../src/cabbie/shortcut.js';
import {parseStatus, type MacKeysModel} from '../src/cabbie/status.js';
import {
    menuEntries,
    NOT_RUNNING_SUBTITLE,
    PAUSED_SUBTITLE,
    TILE_TITLE,
    tileStateOf,
    tileView,
    type TileState,
} from '../src/cabbie/tile.js';

const STATUS = {
    enabled: true,
    features: {terminal_ergo: true, macos_globals: false},
    settings: {capslock_mode: 'cmd', option_chars: 'us'},
    setting_choices: {
        capslock_mode: ['caps', 'cmd'],
        option_chars: ['off', 'us'],
    },
};

function model(daemonEnabled: unknown, raw: Record<string, unknown> = STATUS): MacKeysModel {
    return parseStatus({...raw, enabled: daemonEnabled})!;
}

const state = (preference: boolean, daemonPresent: boolean, m: MacKeysModel | null): TileState =>
    ({preference, daemonPresent, model: m});

describe('tileView: every preference and daemon state', () => {
    // [preference, daemon, expected subtitle, checked, action, menu]
    // daemon: 'absent', 'unread' (present, Status() not answered),
    // 'null' (Status() without a boolean enabled), true, false.
    type Daemon = 'absent' | 'unread' | 'null' | boolean;
    const rows: [boolean, Daemon, string | null, boolean, 'preference' | 'reapply', boolean][] = [
        [true, 'absent', NOT_RUNNING_SUBTITLE, true, 'preference', false],
        [false, 'absent', NOT_RUNNING_SUBTITLE, false, 'preference', false],
        [true, 'unread', null, true, 'preference', false],
        [false, 'unread', null, false, 'preference', false],
        [true, 'null', null, true, 'preference', true],
        [false, 'null', null, false, 'preference', true],
        [true, true, null, true, 'preference', true],
        [false, false, null, false, 'preference', true],
        [true, false, PAUSED_SUBTITLE, false, 'reapply', true],
        [false, true, null, true, 'reapply', true],
    ];
    for (const [preference, daemon, subtitle, checked, action, menuEnabled] of rows) {
        test(`preference ${preference}, daemon ${daemon}`, () => {
            const s =
                daemon === 'absent' ? state(preference, false, null)
                : daemon === 'unread' ? state(preference, true, null)
                : state(preference, true, model(daemon === 'null' ? 'yes' : daemon));
            assert.deepEqual(tileView(s), {title: TILE_TITLE, subtitle, checked, action, menuEnabled});
        });
    }

    test('absent wins over a stale model', () => {
        const view = tileView(state(true, false, model(false)));
        assert.equal(view.subtitle, NOT_RUNNING_SUBTITLE);
        assert.equal(view.action, 'preference');
        assert.equal(view.menuEnabled, false);
    });

    test('no menu when Status() has neither features nor choice groups', () => {
        const empty = model(true, {});
        assert.deepEqual(empty.features, []);
        assert.deepEqual(empty.choiceGroups, []);
        assert.equal(tileView(state(true, true, empty)).menuEnabled, false);
    });

    test('tileStateOf reads the controller fields', () => {
        const m = model(true);
        assert.deepEqual(
            tileStateOf({enabled: false, daemonPresent: true, model: m}),
            {preference: false, daemonPresent: true, model: m},
        );
    });
});

describe('menuEntries', () => {
    test('features as checks, then a radio section per setting', () => {
        assert.deepEqual(menuEntries(model(true)), [
            {kind: 'section', label: 'Features'},
            {kind: 'check', label: 'macOS global shortcuts', checked: false,
                action: {kind: 'feature', name: 'macos_globals', on: true}},
            {kind: 'check', label: 'Terminal shortcuts', checked: true,
                action: {kind: 'feature', name: 'terminal_ergo', on: false}},
            {kind: 'section', label: 'Caps Lock'},
            {kind: 'radio', label: 'Caps Lock', selected: false,
                action: {kind: 'setting', name: 'capslock_mode', value: 'caps'}},
            {kind: 'radio', label: 'Cmd', selected: true, action: null},
            {kind: 'section', label: 'Option key characters'},
            {kind: 'radio', label: 'Off', selected: false,
                action: {kind: 'setting', name: 'option_chars', value: 'off'}},
            {kind: 'radio', label: 'U.S.', selected: true, action: null},
        ]);
    });

    test('null model: nothing', () => {
        assert.deepEqual(menuEntries(null), []);
    });

    test('no Features section without features', () => {
        const entries = menuEntries(model(true, {...STATUS, features: {}}));
        assert.equal(entries.filter(e => e.kind === 'section' && e.label === 'Features').length, 0);
        assert.equal(entries[0].kind, 'section');
        assert.deepEqual(entries[0], {kind: 'section', label: 'Caps Lock'});
    });

    test('a setting with no reported value selects nothing and offers every choice', () => {
        const entries = menuEntries(model(true, {
            ...STATUS,
            features: {},
            settings: {capslock_mode: 'bogus'},
            setting_choices: {capslock_mode: ['caps', 'cmd']},
        }));
        assert.deepEqual(entries, [
            {kind: 'section', label: 'Caps Lock'},
            {kind: 'radio', label: 'Caps Lock', selected: false,
                action: {kind: 'setting', name: 'capslock_mode', value: 'caps'}},
            {kind: 'radio', label: 'Cmd', selected: false,
                action: {kind: 'setting', name: 'capslock_mode', value: 'cmd'}},
        ]);
    });

    test('malformed Status() entries are left out, the rest stays', () => {
        const entries = menuEntries(model(true, {
            features: {macos_globals: 'yes', terminal_ergo: true, user_a: 1},
            settings: {capslock_mode: 'caps', option_chars: 'us'},
            setting_choices: {capslock_mode: ['caps', 7], option_chars: []},
        }));
        assert.deepEqual(entries, [
            {kind: 'section', label: 'Features'},
            {kind: 'check', label: 'Terminal shortcuts', checked: true,
                action: {kind: 'feature', name: 'terminal_ergo', on: false}},
        ]);
    });

    test('features or setting_choices of the wrong type: nothing', () => {
        assert.deepEqual(menuEntries(model(true, {features: [true], setting_choices: 'x'})), []);
    });
});

describe('toggle shortcut setting', () => {
    test('the key name', () => {
        assert.equal(TOGGLE_SHORTCUT_KEY, 'toggle-mac-keys');
    });

    test('text for a value: the first accelerator, or blank when unbound', () => {
        assert.equal(shortcutText([]), '');
        assert.equal(shortcutText(['<Super><Alt>k']), '<Super><Alt>k');
        assert.equal(shortcutText(['<Super>m', '<Ctrl>m']), '<Super>m');
    });

    const normalize = (accel: string) =>
        accel === '<super><alt>K' || accel === '<Super><Alt>k' ? '<Super><Alt>k' : accel === 'empty' ? '' : null;

    test('blank text unbinds', () => {
        assert.deepEqual(shortcutValue('', normalize), []);
        assert.deepEqual(shortcutValue('   ', normalize), []);
    });

    test('a valid accelerator is stored in its normalized form', () => {
        assert.deepEqual(shortcutValue('  <super><alt>K ', normalize), ['<Super><Alt>k']);
    });

    test('an invalid accelerator is rejected', () => {
        assert.equal(shortcutValue('Super+K', normalize), null);
        assert.equal(shortcutValue('empty', normalize), null);
    });
});
