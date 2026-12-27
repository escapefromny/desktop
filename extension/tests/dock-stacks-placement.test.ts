// Where stack tiles go (DK-42) in every list `buildItems` makes: with and
// without the Show Apps tile, apps, running apps and recent apps, with no
// stacks, the Applications stack on and off, and DK-38's separator rule.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {type AppFacts, buildItems, type DockItem} from '../src/dock/model.js';
import {parseStacks} from '../src/dock/stacks/entries.js';
import {
    APPLICATIONS_STACK_KEY, folderStackKey, type PlacedItem, placeStacks, stackItems,
} from '../src/dock/stacks/placement.js';

const ENV = {downloadDir: '/home/u/Downloads'};
const keysOf = (items: readonly PlacedItem[]) => items.map(i => i.key);
const FOLDERS = parseStacks([{path: 'xdg:download'}, {path: '/home/u/Documents/'}], ENV);
const FOLDER_KEYS = ['stack:/home/u/Downloads', 'stack:/home/u/Documents'];

const CASES: [string, AppFacts, string[]][] = [
    ['no apps', {favorites: [], running: []}, []],
    ['favorites', {favorites: ['a', 'b'], running: []}, []],
    ['running only', {favorites: [], running: ['e']}, ['e']],
    ['recent only', {favorites: [], running: [], recent: ['r']}, []],
    ['everything', {favorites: ['a'], running: ['a', 'e'], recent: ['r']}, ['e']],
];

/** The dock without stacks, then the same with the stacks expected before Trash. */
function expectWith(base: readonly DockItem[], stacks: readonly string[]): string[] {
    const keys = keysOf(base);
    return [...keys.slice(0, -1), ...stacks, 'trash'];
}

function checkSeparators(items: readonly PlacedItem[]): void {
    assert.notEqual(items[0]?.kind, 'separator', 'a separator only follows something');
    items.forEach((it, i) => {
        if (it.kind === 'separator') assert.ok(i > 0 && items[i - 1].kind !== 'separator' && i < items.length - 1);
    });
}

describe('stack placement: stackItems', () => {
    test('Applications first when on, then the folders in stored order, keyed by resolved path', () => {
        assert.deepEqual(stackItems(true, FOLDERS), [
            {kind: 'stack', key: APPLICATIONS_STACK_KEY, stack: 'applications'},
            {kind: 'stack', key: 'stack:/home/u/Downloads', stack: 'folder', path: '/home/u/Downloads'},
            {kind: 'stack', key: 'stack:/home/u/Documents', stack: 'folder', path: '/home/u/Documents'},
        ]);
        assert.deepEqual(keysOf(stackItems(false, FOLDERS)), FOLDER_KEYS);
        assert.deepEqual(stackItems(false, []), []);
        assert.deepEqual(keysOf(stackItems(true, [])), ['stack:apps']);
    });

    test('keys: stack:apps cannot collide with a folder (resolved paths start with /)', () => {
        assert.equal(APPLICATIONS_STACK_KEY, 'stack:apps');
        assert.equal(folderStackKey('/apps'), 'stack:/apps');
        assert.notEqual(folderStackKey('/apps'), APPLICATIONS_STACK_KEY);
    });

    test('a folder given twice is placed once', () => {
        assert.deepEqual(keysOf(stackItems(false, [...FOLDERS, FOLDERS[0]])), FOLDER_KEYS);
    });
});

describe('stack placement: placeStacks', () => {
    for (const showApps of [true, false]) {
        for (const [name, facts, order] of CASES) {
            const base = buildItems(facts, order, showApps);
            const label = `${showApps ? 'tile' : 'no tile'}, ${name}`;

            test(`${label}: no stacks leaves the list as it is`, () => {
                assert.deepEqual(placeStacks(base, []), base);
            });

            for (const apps of [true, false]) {
                test(`${label}, Applications ${apps ? 'on' : 'off'}: stacks sit between the last separator and Trash`, () => {
                    const stacks = stackItems(apps, FOLDERS);
                    const out = placeStacks(base, stacks);
                    const want = [...(apps ? ['stack:apps'] : []), ...FOLDER_KEYS];
                    assert.deepEqual(keysOf(out), expectWith(base, want));
                    checkSeparators(out);
                    const first = out.findIndex(i => i.kind === 'stack');
                    const before = out[first - 1];
                    if (base.length > 1) assert.equal(before?.key, 'separator:trash');
                    else assert.equal(first, 0, 'nothing before the stacks: no separator');
                    assert.deepEqual(out.filter(i => i.kind !== 'stack'), base, 'the rest is unchanged');
                });
            }
        }
    }

    test('an empty dock with stacks is [stacks…, Trash] (DK-38)', () => {
        const out = placeStacks(buildItems({favorites: [], running: []}, [], false), stackItems(true, FOLDERS));
        assert.deepEqual(keysOf(out), ['stack:apps', ...FOLDER_KEYS, 'trash']);
    });

    test('Applications only, with the tile on', () => {
        const out = placeStacks(buildItems({favorites: ['a'], running: []}, [], true), stackItems(true, []));
        assert.deepEqual(keysOf(out), ['show-apps', 'app:a', 'separator:trash', 'stack:apps', 'trash']);
    });

    test('recent apps keep their own separator; the stacks come after the last one', () => {
        const base = buildItems({favorites: ['a'], running: [], recent: ['r']}, [], true);
        assert.deepEqual(keysOf(placeStacks(base, stackItems(false, FOLDERS))),
            ['show-apps', 'app:a', 'separator:recent', 'app:r', 'separator:trash', ...FOLDER_KEYS, 'trash']);
    });

    test('a list with no Trash gets the stacks at its end; the input is not changed', () => {
        const items: DockItem[] = [{kind: 'show-apps', key: 'show-apps'}];
        const copy = [...items];
        assert.deepEqual(keysOf(placeStacks(items, stackItems(true, []))), ['show-apps', 'stack:apps']);
        assert.deepEqual(items, copy);
    });
});
