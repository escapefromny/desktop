import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {choiceLabel, derivedLabel, featureLabel} from '../src/cabbie/labels.js';

// Every name in keys.md §Features and settings, with its menu label.
const FEATURES: [string, string][] = [
    ['macos_globals', 'macOS global shortcuts'],
    ['terminal_ergo', 'Terminal shortcuts'],
    ['finder_mods', 'Finder-style file manager keys'],
    ['enter_to_rename', 'Enter renames in file managers'],
    ['browser_shortcuts', 'Browser shortcuts'],
    ['vscode_shortcuts', 'VS Code shortcuts'],
    ['dialog_ergo', 'Dialog shortcuts'],
    ['level3_left_alt', 'Left Alt as AltGr (level 3)'],
    ['user_a', 'User flag A'],
    ['user_b', 'User flag B'],
    ['user_c', 'User flag C'],
    ['user_d', 'User flag D'],
    ['user_e', 'User flag E'],
    ['user_f', 'User flag F'],
];
const CAPSLOCK: [string, string][] = [
    ['caps', 'Caps Lock'],
    ['caps_and_cmd', 'Tap for Caps Lock, hold for Cmd'],
    ['cmd', 'Cmd'],
    ['esc_and_cmd', 'Tap for Escape, hold for Cmd'],
    ['esc_and_lctrl', 'Tap for Escape, hold for Ctrl'],
    ['esc_and_lctrl_role_swap', 'Tap for Escape, hold for Ctrl; Left Ctrl is Caps Lock'],
    ['lctrl_role_swap', 'Ctrl; Left Ctrl is Caps Lock'],
];
const OPTION_CHARS: [string, string][] = [
    ['off', 'Off'],
    ['us', 'U.S.'],
    ['abc', 'ABC Extended'],
];

function assertDistinct(pairs: [string, string][]): void {
    assert.equal(new Set(pairs.map(p => p[1])).size, pairs.length, 'labels are distinct');
}

describe('featureLabel', () => {
    test('labels every spec feature flag', () => {
        assert.deepEqual(FEATURES.map(([name]) => [name, featureLabel(name)]), FEATURES);
        assertDistinct(FEATURES);
    });

    test('derives a label for an unknown flag', () => {
        assert.equal(featureLabel('new_flag'), 'New flag');
        assert.equal(featureLabel('user_g'), 'User g');
    });

    test('ignores inherited object keys', () => {
        assert.equal(featureLabel('constructor'), 'Constructor');
        assert.equal(featureLabel('__proto__'), '  proto  ');
        assert.equal(featureLabel('toString'), 'ToString');
    });
});

describe('choiceLabel', () => {
    test('labels every capslock_mode value', () => {
        assert.deepEqual(
            CAPSLOCK.map(([value]) => [value, choiceLabel('capslock_mode', value)]),
            CAPSLOCK,
        );
        assertDistinct(CAPSLOCK);
    });

    test('labels every option_chars value', () => {
        assert.deepEqual(
            OPTION_CHARS.map(([value]) => [value, choiceLabel('option_chars', value)]),
            OPTION_CHARS,
        );
        assertDistinct(OPTION_CHARS);
    });

    test('tables values per setting', () => {
        assert.equal(choiceLabel('capslock_mode', 'us'), 'Us');
        assert.equal(choiceLabel('option_chars', 'esc_and_cmd'), 'Esc and cmd');
        assert.equal(choiceLabel('option_chars', 'caps'), 'Caps');
    });

    test('derives a label for an unknown value or setting', () => {
        assert.equal(choiceLabel('capslock_mode', 'hyper_mode'), 'Hyper mode');
        assert.equal(choiceLabel('pc_layout', 'position'), 'Position');
    });

    test('ignores inherited object keys', () => {
        assert.equal(choiceLabel('toString', 'caps'), 'Caps');
        assert.equal(choiceLabel('capslock_mode', 'constructor'), 'Constructor');
    });
});

describe('derivedLabel', () => {
    test('turns underscores into spaces and capitalizes', () => {
        assert.equal(derivedLabel('browser_shortcuts'), 'Browser shortcuts');
        assert.equal(derivedLabel('level3_left_alt'), 'Level3 left alt');
        assert.equal(derivedLabel('x'), 'X');
        assert.equal(derivedLabel(''), '');
    });
});
