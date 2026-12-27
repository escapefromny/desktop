import {describe, test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

import {skipped} from '../src/dock/icon-fit.js';
import {
    ANIMATE_OPENING_KEY, clampMagnification, CONFIG_KEYS, ENABLED_KEY, ICON_KEYS, ICON_NORMALIZE_SKIP_KEY, ITEM_KEYS,
    MAGNIFICATION_KEY, readConfig, SHOW_APPS_BUTTON_KEY, SHOW_INDICATORS_KEY,
} from '../src/dock/settings.js';
import {MAGNIFICATION_DEFAULT, MAGNIFICATION_MAX, MAGNIFICATION_MIN} from '../src/dock/tuning.js';
import {FakeDockSettings} from './dock-fakes.js';

const SCHEMA = readFileSync('schemas/org.gnome.shell.extensions.escapefromny.gschema.xml', 'utf8');

function keyBlock(name: string): string {
    const m = SCHEMA.match(new RegExp(`<key name="${name}" type="(\\w+)">([\\s\\S]*?)</key>`));
    assert.ok(m, `schema has ${name}`);
    return `type=${m[1]}\n${m[2]}`;
}

describe('dock settings: parsing', () => {
    test('readConfig reads the active dock config keys and clamps magnification', () => {
        const s = new FakeDockSettings();
        s.values.set(SHOW_INDICATORS_KEY, false);
        s.values.set(MAGNIFICATION_KEY, 300);
        s.values.set(ANIMATE_OPENING_KEY, false);
        s.values.set(SHOW_APPS_BUTTON_KEY, false);
        assert.deepEqual(readConfig(s), {
            showIndicators: false, magnification: 128, animateOpening: false, showAppsButton: false,
        });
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

    test('key groups stay disjoint', () => {
        assert.deepEqual([...CONFIG_KEYS], [MAGNIFICATION_KEY, SHOW_INDICATORS_KEY, ANIMATE_OPENING_KEY]);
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

    test('dock-magnification: 0 (Off) to 128, default 88', () => {
        const k = keyBlock(MAGNIFICATION_KEY);
        assert.match(k, /type=i/);
        assert.match(k, new RegExp(`<range min="0" max="${MAGNIFICATION_MAX}"/>`));
        assert.match(k, new RegExp(`<default>${MAGNIFICATION_DEFAULT}</default>`));
        assert.equal(MAGNIFICATION_DEFAULT, 88);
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
        for (const dropped of ['dock-renderer', 'dock-position', 'dock-icon-size', 'dock-autohide', 'dock-debug-overlay']) {
            assert.doesNotMatch(SCHEMA, new RegExp(`<key name="${dropped}"`));
        }
    });
});
