// Stack sorting (DK-41): every field in both orders, the creation-time
// fallback, ties and stability, hidden and backup files, numeric-aware
// names through the default and the platform-free comparison, a swapped
// comparison, and the fan's and pile's first items.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {
    arrangeStack, dateOf, defaultNameCompare, isShown, plainNameCompare, type StackFileInfo, stackComparator,
    takeFirst,
} from '../src/dock/stacks/sort.js';
import {SORT_FIELDS, SORT_ORDERS} from '../src/dock/stacks/keys.js';
import {STACK_PILE_ITEMS} from '../src/dock/tuning.js';

function file(name: string, over: Partial<StackFileInfo> = {}): StackFileInfo {
    return {name, displayName: name, modified: 0, created: null, kind: 'Document', hidden: false, backup: false,
        directory: false, ...over};
}

const names = (items: readonly StackFileInfo[]) => items.map(i => i.name);

/** Every permutation of a short list: the sort must not depend on input order. */
function permutations<T>(xs: readonly T[]): T[][] {
    if (xs.length <= 1) return [[...xs]];
    return xs.flatMap((x, i) => permutations([...xs.slice(0, i), ...xs.slice(i + 1)]).map(p => [x, ...p]));
}

function assertOrder(items: readonly StackFileInfo[], field: Parameters<typeof arrangeStack>[1],
    order: Parameters<typeof arrangeStack>[2], want: string[]): void {
    for (const p of permutations(items)) assert.deepEqual(names(arrangeStack(p, field, order)), want, `${field} ${order}`);
}

describe('stack sort: name', () => {
    const items = [file('b.txt'), file('A.txt'), file('file10'), file('file2'), file('c-dir', {directory: true})];

    test('ascending is A to Z, case-insensitive and numeric-aware, folders among files', () => {
        assertOrder(items, 'name', 'ascending', ['A.txt', 'b.txt', 'c-dir', 'file2', 'file10']);
    });

    test('descending is exactly ascending reversed', () => {
        assertOrder(items, 'name', 'descending', ['file10', 'file2', 'c-dir', 'b.txt', 'A.txt']);
    });

    test('compares display names, not raw names', () => {
        const v = [file('zz', {displayName: 'Alpha'}), file('aa', {displayName: 'Beta'})];
        assertOrder(v, 'name', 'ascending', ['zz', 'aa']);
    });

    test('names equal to the comparison fall back to the raw name, reversed in descending', () => {
        const v = [file('readme'), file('README'), file('Readme')];
        assertOrder(v, 'name', 'ascending', ['README', 'Readme', 'readme']);
        assertOrder(v, 'name', 'descending', ['readme', 'Readme', 'README']);
    });
});

describe('stack sort: dates', () => {
    const items = [
        file('old', {modified: 100, created: 900}),
        file('new', {modified: 300, created: 100}),
        file('mid', {modified: 200, created: null}),
    ];

    test('date modified: ascending oldest first, descending newest first', () => {
        assertOrder(items, 'date-modified', 'ascending', ['old', 'mid', 'new']);
        assertOrder(items, 'date-modified', 'descending', ['new', 'mid', 'old']);
    });

    test('date created uses the birth time, and the modification time where there is none', () => {
        // created: old 900, new 100, mid falls back to 200.
        assertOrder(items, 'date-created', 'ascending', ['new', 'mid', 'old']);
        assertOrder(items, 'date-created', 'descending', ['old', 'mid', 'new']);
    });

    test('with no birth times at all, date created is date modified', () => {
        const v = items.map(i => ({...i, created: null}));
        for (const order of SORT_ORDERS) {
            assert.deepEqual(names(arrangeStack(v, 'date-created', order)), names(arrangeStack(v, 'date-modified', order)));
        }
    });

    test('equal dates fall back to name ascending in both orders', () => {
        const v = [file('b', {modified: 5}), file('a', {modified: 5}), file('c', {modified: 9}), file('A', {modified: 5})];
        assertOrder(v, 'date-modified', 'ascending', ['A', 'a', 'b', 'c']);
        assertOrder(v, 'date-modified', 'descending', ['c', 'A', 'a', 'b']);
    });

    test('dateOf: fallback and dates that are not numbers', () => {
        assert.equal(dateOf(file('x', {modified: 7, created: 3}), 'date-created'), 3);
        assert.equal(dateOf(file('x', {modified: 7, created: 0}), 'date-created'), 0);
        assert.equal(dateOf(file('x', {modified: 7}), 'date-created'), 7);
        assert.equal(dateOf(file('x', {modified: 7, created: Number.NaN}), 'date-created'), 7);
        assert.equal(dateOf(file('x', {modified: Number.NaN}), 'date-modified'), 0);
        assert.equal(dateOf(file('x', {modified: 7, created: 3}), 'date-modified'), 7);
    });

    test('a file with an unreadable date still sorts totally', () => {
        const v = [file('b', {modified: Number.NaN}), file('a', {modified: 5}), file('c', {modified: Number.NaN})];
        assertOrder(v, 'date-modified', 'ascending', ['b', 'c', 'a']);
    });
});

describe('stack sort: kind', () => {
    const items = [
        file('song.mp3', {kind: 'MP3 audio'}),
        file('b.pdf', {kind: 'PDF document'}),
        file('a.pdf', {kind: 'PDF document'}),
        file('Photos', {kind: 'Folder', directory: true}),
        file('notes', {kind: 'plain text document'}),
    ];

    test('ascending: by kind A to Z, ties by name', () => {
        assertOrder(items, 'kind', 'ascending', ['Photos', 'song.mp3', 'a.pdf', 'b.pdf', 'notes']);
    });

    test('descending: kinds Z to A, ties still by name ascending', () => {
        assertOrder(items, 'kind', 'descending', ['notes', 'a.pdf', 'b.pdf', 'song.mp3', 'Photos']);
    });
});

describe('stack sort: totality and stability', () => {
    test('every field and order gives one order whatever the input order', () => {
        const v = [
            file('x', {modified: 1, created: 1, kind: 'K'}), file('X', {modified: 1, created: 1, kind: 'K'}),
            file('y', {modified: 1, created: null, kind: 'k'}), file('z', {modified: 2, created: 1, kind: 'J'}),
        ];
        for (const field of SORT_FIELDS) for (const order of SORT_ORDERS) {
            const first = names(arrangeStack(v, field, order));
            for (const p of permutations(v)) assert.deepEqual(names(arrangeStack(p, field, order)), first, `${field} ${order}`);
        }
    });

    test('the comparator is antisymmetric and zero only for the same name', () => {
        const v = [file('a', {modified: 1}), file('A', {modified: 1}), file('b', {modified: 1, kind: 'Z'})];
        for (const field of SORT_FIELDS) for (const order of SORT_ORDERS) {
            const cmp = stackComparator(field, order);
            for (const a of v) for (const b of v) {
                assert.ok(Math.sign(cmp(a, b)) + Math.sign(cmp(b, a)) === 0, `${field} ${order} ${a.name} ${b.name}`);
                assert.equal(cmp(a, b) === 0, a.name === b.name);
            }
        }
    });

    test('arrange returns a new array and keeps extra fields of the items', () => {
        const v = [{...file('b'), uri: 'file:///b'}, {...file('a'), uri: 'file:///a'}];
        const out = arrangeStack(v, 'name', 'ascending');
        assert.deepEqual(out.map(i => i.uri), ['file:///a', 'file:///b']);
        assert.deepEqual(names(v), ['b', 'a']);
    });
});

describe('stack sort: hidden and backup files', () => {
    test('leading dot, is-hidden and is-backup are left out, in every sort', () => {
        const v = [file('.cache'), file('shown'), file('secret', {hidden: true}), file('notes~', {backup: true}),
            file('.dir', {directory: true})];
        for (const field of SORT_FIELDS) for (const order of SORT_ORDERS) {
            assert.deepEqual(names(arrangeStack(v, field, order)), ['shown']);
        }
    });

    test('isShown', () => {
        assert.equal(isShown(file('a')), true);
        assert.equal(isShown(file('a.b')), true);
        assert.equal(isShown(file('.a')), false);
        assert.equal(isShown(file('a', {hidden: true})), false);
        assert.equal(isShown(file('a', {backup: true})), false);
    });

    test('an empty folder or one with only hidden files is empty', () => {
        assert.deepEqual(arrangeStack([], 'name', 'ascending'), []);
        assert.deepEqual(arrangeStack([file('.x')], 'kind', 'descending'), []);
    });
});

describe('stack sort: name comparisons', () => {
    const cases: [string, string, number][] = [
        ['file2', 'file10', -1], ['file10', 'file2', 1], ['a', 'B', -1], ['B', 'a', 1], ['a', 'A', 0],
        ['x01', 'x1', 0], ['x9', 'x009', 0], ['img 2 b', 'img 10 a', -1], ['a', 'ab', -1], ['', 'a', -1],
        ['2', 'a', -1], ['v1.10', 'v1.9', 1], ['report', 'report', 0],
    ];

    test('the default (Intl.Collator) is case-insensitive and numeric-aware', () => {
        for (const [a, b, want] of cases) assert.equal(Math.sign(defaultNameCompare(a, b)), want, `${a} vs ${b}`);
        assert.equal(defaultNameCompare('é', 'e'), 0, 'accents count as the base letter');
    });

    test('the platform-free comparison agrees on these', () => {
        for (const [a, b, want] of cases) assert.equal(Math.sign(plainNameCompare(a, b)), want, `${a} vs ${b}`);
        assert.equal(Math.sign(plainNameCompare('1'.repeat(30), '2')), 1, 'long digit runs compare by value');
    });

    test('the comparison is swappable', () => {
        const v = [file('a'), file('b'), file('c')];
        const reverse = (a: string, b: string) => (a < b ? 1 : a > b ? -1 : 0);
        assert.deepEqual(names(arrangeStack(v, 'name', 'ascending', reverse)), ['c', 'b', 'a']);
        const caseSensitive = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
        assert.deepEqual(names(arrangeStack([file('b'), file('A'), file('a')], 'name', 'ascending', caseSensitive)),
            ['A', 'a', 'b']);
        assert.deepEqual(names(arrangeStack([file('b', {kind: 'x'}), file('a', {kind: 'y'})], 'kind', 'ascending',
            reverse)), ['a', 'b'], 'kind uses it too');
    });
});

describe('stack sort: first items', () => {
    const many = Array.from({length: 20}, (_, i) => file(`f${i}`));

    test('the pile takes its first few items', () => {
        assert.equal(STACK_PILE_ITEMS, 3);
        assert.deepEqual(names(takeFirst(many, STACK_PILE_ITEMS)), names(many.slice(0, STACK_PILE_ITEMS)));
        assert.deepEqual(names(takeFirst(many, 13)), names(many.slice(0, 13)));
    });

    test('fewer items than asked, zero, negative or fractional counts', () => {
        assert.deepEqual(names(takeFirst(many.slice(0, 2), 13)), ['f0', 'f1']);
        assert.deepEqual(takeFirst(many, 0), []);
        assert.deepEqual(takeFirst(many, -1), []);
        assert.deepEqual(names(takeFirst(many, 2.9)), ['f0', 'f1']);
    });

    test('first in sort order: newest downloads first in descending date created', () => {
        const v = Array.from({length: 15}, (_, i) => file(`d${i}`, {modified: i, created: i}));
        assert.deepEqual(names(takeFirst(arrangeStack(v, 'date-created', 'descending'), 3)), ['d14', 'd13', 'd12']);
    });
});
