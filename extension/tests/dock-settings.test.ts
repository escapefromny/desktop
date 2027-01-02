import {describe, test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

import {skipped} from '../src/dock/icon-fit.js';
import {
    ANIMATE_OPENING_KEY, clampIconSize, clampMagnification, clampOpacity, CONFIG_KEYS, ENABLED_KEY, GRID_OPACITY_KEY, ICON_KEYS,
    ICON_NORMALIZE_SKIP_KEY, ICON_SIZE_KEY, ITEM_KEYS, MAGNIFICATION_KEY, OPACITY_KEY, readConfig, SHOW_APPS_BUTTON_KEY,
    SHOW_INDICATORS_KEY,
} from '../src/dock/settings.js';
import {
    ICON_SIZE_DEFAULT, ICON_SIZE_MAX, ICON_SIZE_MIN, MAGNIFICATION_DEFAULT, MAGNIFICATION_MAX, MAGNIFICATION_MIN,
    GRID_OPACITY_DEFAULT, OPACITY_DEFAULT, OPACITY_MAX,
} from '../src/dock/tuning.js';
import {FakeDockSettings} from './dock-fakes.js';

const SCHEMA = readFileSync('schemas/org.gnome.shell.extensions.escapefromny.gschema.xml', 'utf8');

function keyBlock(name: string): string {
    const m = SCHEMA.match(new RegExp(`<key name="${name}" type="(\\w+)">([\\s\\S]*?)</key>`));
    assert.ok(m, `schema has ${name}`);
    return `type=${m[1]}\n${m[2]}`;
}

describe('dock settings: parsing', () => {
    test('readConfig reads the active dock config keys and clamps its numbers', () => {
        const s = new FakeDockSettings();
        s.values.set(ICON_SIZE_KEY, 64);
        s.values.set(SHOW_INDICATORS_KEY, false);
        s.values.set(MAGNIFICATION_KEY, 300);
        s.values.set(ANIMATE_OPENING_KEY, false);
        s.values.set(OPACITY_KEY, 300);
        s.values.set(GRID_OPACITY_KEY, -5);
        s.values.set(SHOW_APPS_BUTTON_KEY, false);
        assert.deepEqual(readConfig(s), {
            iconSize: 64, showIndicators: false, magnification: 128, animateOpening: false, opacity: 100, gridOpacity: 0,
            showAppsButton: false,
        });
    });

    test('icon size is clamped to 16-128 and rounded', () => {
        assert.equal(clampIconSize(0), ICON_SIZE_MIN);
        assert.equal(clampIconSize(-4), ICON_SIZE_MIN);
        assert.equal(clampIconSize(15), 16);
        assert.equal(clampIconSize(48), 48);
        assert.equal(clampIconSize(63.6), 64);
        assert.equal(clampIconSize(128), 128);
        assert.equal(clampIconSize(129), ICON_SIZE_MAX);
        assert.equal(clampIconSize(Number.NaN), ICON_SIZE_DEFAULT);
    });

    test('magnification: 0 is Off, the rest is clamped to 16-128 and rounded', () => {
        assert.equal(clampMagnification(0), 0);
        assert.equal(clampMagnification(-4), 0);
        assert.equal(clampMagnification(1), MAGNIFICATION_MIN);
        assert.equal(clampMagnification(15), 16);
        assert.equal(clampMagnification(16), 16);
        assert.equal(clampMagnification(88), 88);
        assert.equal(clampMagnification(87.6), 88);
        assert.equal(clampMagnification(128), 128);
        assert.equal(clampMagnification(129), MAGNIFICATION_MAX);
        assert.equal(clampMagnification(Number.NaN), MAGNIFICATION_DEFAULT);
    });

    test('opacity is clamped to 0-100 and rounded', () => {
        for (const [value, is] of [[-4, 0], [0, 0], [54.6, 55], [100, 100], [101, OPACITY_MAX], [Number.NaN, OPACITY_DEFAULT]])
            assert.equal(clampOpacity(value), is, `${value}`);
        assert.equal(clampOpacity(Number.NaN, GRID_OPACITY_DEFAULT), GRID_OPACITY_DEFAULT);
    });

    test('key groups stay disjoint', () => {
        assert.deepEqual([...CONFIG_KEYS], [ICON_SIZE_KEY, MAGNIFICATION_KEY, SHOW_INDICATORS_KEY, ANIMATE_OPENING_KEY, OPACITY_KEY, GRID_OPACITY_KEY]);
        assert.deepEqual([...ICON_KEYS], [ICON_NORMALIZE_SKIP_KEY]);
        for (const k of CONFIG_KEYS) {
            assert.ok(!(ITEM_KEYS as readonly string[]).includes(k));
            assert.ok(!(ICON_KEYS as readonly string[]).includes(k));
        }
        assert.ok(!(ITEM_KEYS as readonly string[]).includes(ICON_NORMALIZE_SKIP_KEY));
    });

    test('skipped matches app ids with or without .desktop suffix', () => {
        assert.equal(skipped('org.gnome.Nautilus.desktop', ['org.gnome.Nautilus']), true);
        assert.equal(skipped('org.gnome.Nautilus', ['org.gnome.Nautilus.desktop']), true);
        assert.equal(skipped('trash', ['trash']), true);
        assert.equal(skipped('org.gnome.Nautilus.desktop', ['other']), false);
    });
});

describe('dock settings: schema', () => {
    test('dock-enabled is a boolean, on by default', () => {
        const k = keyBlock(ENABLED_KEY);
        assert.match(k, /type=b/);
        assert.match(k, /<default>true<\/default>/);
    });

    test('dock-icon-size: 16 to 128, default 48', () => {
        const k = keyBlock(ICON_SIZE_KEY);
        assert.match(k, /type=i/);
        assert.match(k, new RegExp(`<range min="${ICON_SIZE_MIN}" max="${ICON_SIZE_MAX}"/>`));
        assert.match(k, new RegExp(`<default>${ICON_SIZE_DEFAULT}</default>`));
        assert.equal(ICON_SIZE_DEFAULT, 48);
    });

    test('dock-magnification: 0 (Off) to 128, default 88', () => {
        const k = keyBlock(MAGNIFICATION_KEY);
        assert.match(k, /type=i/);
        assert.match(k, new RegExp(`<range min="0" max="${MAGNIFICATION_MAX}"/>`));
        assert.match(k, new RegExp(`<default>${MAGNIFICATION_DEFAULT}</default>`));
        assert.equal(MAGNIFICATION_DEFAULT, 88);
    });

    test('dock-opacity: 0 to 100, default 80', () => {
        const k = keyBlock(OPACITY_KEY);
        assert.match(k, /type=i/);
        assert.match(k, new RegExp(`<range min="0" max="${OPACITY_MAX}"/>`));
        assert.match(k, new RegExp(`<default>${OPACITY_DEFAULT}</default>`));
        assert.equal(OPACITY_DEFAULT, 80);
    });

    test('dock-grid-opacity: 0 to 100, default 82', () => {
        const k = keyBlock(GRID_OPACITY_KEY);
        assert.match(k, /type=i/);
        assert.match(k, new RegExp(`<range min="0" max="${OPACITY_MAX}"/>`));
        assert.match(k, new RegExp(`<default>${GRID_OPACITY_DEFAULT}</default>`));
        assert.equal(GRID_OPACITY_DEFAULT, 82);
    });

    test('dock-show-indicators and dock-animate-opening are booleans, on by default', () => {
        for (const key of [SHOW_INDICATORS_KEY, ANIMATE_OPENING_KEY]) {
            const k = keyBlock(key);
            assert.match(k, /type=b/);
            assert.match(k, /<default>true<\/default>/);
        }
    });

    test('dock-icon-normalize-skip is a string list, empty by default', () => {
        const k = keyBlock(ICON_NORMALIZE_SKIP_KEY);
        assert.match(k, /type=as/);
        assert.match(k, /<default>\[\]<\/default>/);
    });

    test('dropped in-shell keys are absent from the schema', () => {
        for (const dropped of ['dock-renderer', 'dock-position', 'dock-autohide', 'dock-debug-overlay']) {
            assert.doesNotMatch(SCHEMA, new RegExp(`<key name="${dropped}"`));
        }
    });
});
