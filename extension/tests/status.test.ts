import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {
    PAUSED_LABEL,
    parseStatus,
    settingVariant,
    TOGGLE_LABEL,
    toggleView,
} from '../src/cabbie/status.js';

// Shaped like recursiveUnpack() of the contract's Status() a{sv}.
const status = {
    version: '0.1.0',
    enabled: true,
    screen_focus: true,
    context: 'gui',
    focus: ['org.gnome.Ptyxis', 'org.gnome.Ptyxis', 'bash'],
    groups: ['terminals'],
    active_keymaps: ['base'],
    devices: [{name: 'kbd', class: 'keyboard', kbtype: 'mac', grabbed: true, id: 'd1'}],
    features: {terminal_ergo: true, macos_globals: false, user_a: true},
    settings: {capslock_mode: 'cmd', option_chars: 'us', forced_numpad: true},
    setting_choices: {
        capslock_mode: ['caps', 'caps_and_cmd', 'cmd'],
        option_chars: ['off', 'us', 'abc'],
        pc_layout: ['label', 'position'],
    },
    config_error: '',
};

describe('parseStatus', () => {
    test('builds features sorted by name and the two radio groups', () => {
        assert.deepEqual(parseStatus(status), {
            enabled: true,
            features: [
                {name: 'macos_globals', label: 'macOS global shortcuts', on: false},
                {name: 'terminal_ergo', label: 'Terminal shortcuts', on: true},
                {name: 'user_a', label: 'User flag A', on: true},
            ],
            choiceGroups: [
                {
                    name: 'capslock_mode',
                    label: 'Caps Lock',
                    choices: [
                        {value: 'caps', label: 'Caps Lock'},
                        {value: 'caps_and_cmd', label: 'Tap for Caps Lock, hold for Cmd'},
                        {value: 'cmd', label: 'Cmd'},
                    ],
                    value: 'cmd',
                },
                {
                    name: 'option_chars',
                    label: 'Option key characters',
                    choices: [
                        {value: 'off', label: 'Off'},
                        {value: 'us', label: 'U.S.'},
                        {value: 'abc', label: 'ABC Extended'},
                    ],
                    value: 'us',
                },
            ],
        });
    });

    test('keeps the daemon order of choices', () => {
        const model = parseStatus({
            ...status,
            setting_choices: {capslock_mode: ['lctrl_role_swap', 'caps']},
        });
        assert.deepEqual(
            model?.choiceGroups[0].choices.map(c => c.value),
            ['lctrl_role_swap', 'caps'],
        );
    });

    test('offers only capslock_mode and option_chars as radios', () => {
        const names = parseStatus(status)?.choiceGroups.map(g => g.name);
        assert.deepEqual(names, ['capslock_mode', 'option_chars']);
    });

    test('has no checked choice when the value is not allowed or not a string', () => {
        const model = parseStatus({
            ...status,
            settings: {capslock_mode: 'bogus', option_chars: true},
        });
        assert.deepEqual(model?.choiceGroups.map(g => g.value), [null, null]);
    });

    test('has no checked choice when the setting is missing', () => {
        const model = parseStatus({...status, settings: {}});
        assert.deepEqual(model?.choiceGroups.map(g => g.value), [null, null]);
    });

    test('omits a group whose choices are missing, empty or not strings', () => {
        assert.deepEqual(
            parseStatus({...status, setting_choices: {option_chars: ['off']}})
                ?.choiceGroups.map(g => g.name),
            ['option_chars'],
        );
        assert.deepEqual(
            parseStatus({...status, setting_choices: {capslock_mode: [], option_chars: [1]}})
                ?.choiceGroups,
            [],
        );
        assert.deepEqual(
            parseStatus({...status, setting_choices: {capslock_mode: 'caps'}})?.choiceGroups,
            [],
        );
    });

    test('skips features that are not booleans', () => {
        const model = parseStatus({...status, features: {a: true, b: 'yes', c: 1}});
        assert.deepEqual(model?.features.map(f => f.name), ['a']);
    });

    test('yields an empty model when the menu keys are absent or mistyped', () => {
        assert.deepEqual(parseStatus({}), {enabled: null, features: [], choiceGroups: []});
        assert.deepEqual(
            parseStatus({enabled: 1, features: [], settings: 'x', setting_choices: null}),
            {enabled: null, features: [], choiceGroups: []},
        );
    });

    test('rejects anything that is not a dict', () => {
        for (const raw of [null, undefined, 'status', 7, true, [status]]) {
            assert.equal(parseStatus(raw), null);
        }
    });

    test('does not alias the input choices array', () => {
        const choices = ['off', 'us'];
        const model = parseStatus({setting_choices: {option_chars: choices}});
        choices.push('abc');
        assert.deepEqual(model?.choiceGroups[0].choices.map(c => c.value), ['off', 'us']);
    });
});

describe('parseStatus labels', () => {
    test('labels unknown features and values from their names', () => {
        const model = parseStatus({
            features: {new_flag: true},
            settings: {capslock_mode: 'hyper_mode'},
            setting_choices: {capslock_mode: ['caps', 'hyper_mode']},
        });
        assert.deepEqual(model?.features, [{name: 'new_flag', label: 'New flag', on: true}]);
        assert.deepEqual(model?.choiceGroups[0].choices, [
            {value: 'caps', label: 'Caps Lock'},
            {value: 'hyper_mode', label: 'Hyper mode'},
        ]);
        assert.equal(model?.choiceGroups[0].value, 'hyper_mode');
    });
});

describe('settingVariant', () => {
    test('types strings as s', () => {
        assert.deepEqual(settingVariant('esc_and_cmd'), {signature: 's', value: 'esc_and_cmd'});
        assert.deepEqual(settingVariant(''), {signature: 's', value: ''});
    });

    test('types booleans as b', () => {
        assert.deepEqual(settingVariant(true), {signature: 'b', value: true});
        assert.deepEqual(settingVariant(false), {signature: 'b', value: false});
    });

    test('rejects every other type', () => {
        for (const value of [1, 0, null, undefined, {}, ['s'], 1n]) {
            assert.throws(() => settingVariant(value), TypeError);
        }
    });
});

describe('toggleView', () => {
    test('agrees with the preference while the daemon does or does not report', () => {
        for (const daemon of [null, true, false]) {
            for (const pref of [true, false]) {
                if (daemon !== null && daemon !== pref) continue;
                assert.deepEqual(toggleView(pref, daemon),
                    {label: TOGGLE_LABEL, checked: pref, action: 'preference'});
            }
        }
    });

    test('preference on, daemon off: paused, click re-applies', () => {
        assert.deepEqual(toggleView(true, false),
            {label: PAUSED_LABEL, checked: false, action: 'reapply'});
    });

    test('preference off, daemon on: checked like the daemon, click re-applies', () => {
        assert.deepEqual(toggleView(false, true),
            {label: TOGGLE_LABEL, checked: true, action: 'reapply'});
    });

    test('the paused label differs from the toggle label', () => {
        assert.notEqual(PAUSED_LABEL, TOGGLE_LABEL);
    });
});

describe('parseStatus enabled', () => {
    test('carries the daemon state when it is a boolean', () => {
        assert.equal(parseStatus({...status, enabled: false})?.enabled, false);
        assert.equal(parseStatus({...status, enabled: true})?.enabled, true);
    });

    test('is null when missing or not a boolean', () => {
        for (const enabled of [undefined, null, 0, 1, 'true', {}]) {
            assert.equal(parseStatus({...status, enabled})?.enabled, null);
        }
    });
});
