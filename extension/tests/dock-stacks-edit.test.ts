// Writing `dock-stacks` (DK-40, DK-41): every edit, what it keeps (fields
// it does not know, the path token, ignored entries) and every no-op.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {type RawStack, parseStacks} from '../src/dock/stacks/entries.js';
import {editStacks, sameStacks, type StackEdit} from '../src/dock/stacks/edit.js';
import {defaultOrder, SORT_FIELDS, type SortField} from '../src/dock/stacks/keys.js';

const ENV = {downloadDir: '/home/u/Downloads'};
const DL = '/home/u/Downloads';

const BASE: RawStack[] = [
    {path: 'xdg:download', sort: 'date-created', order: 'descending', display: 'stack', view: 'fan', 'x-a': '1'},
    {path: '/home/u/Documents', 'x-b': '2'},
    {sort: 'kind'},
    {path: '/srv/media/', view: 'list'},
];

const shown = (v: readonly RawStack[]) => parseStacks(v, ENV).map(e => e.resolvedPath);

describe('stack edits: choices', () => {
    test('set sort to a new field sets it and resets order to that field\'s own order', () => {
        for (const from of SORT_FIELDS) {
            for (const sort of SORT_FIELDS.filter(f => f !== from)) {
                for (const start of ['ascending', 'descending']) {
                    const v = [{path: '/d', sort: from, order: start}];
                    const out = editStacks(v, {kind: 'set-sort', path: '/d', sort}, ENV);
                    assert.deepEqual(out, [{path: '/d', sort, order: defaultOrder(sort)}], `${from} -> ${sort} from ${start}`);
                }
            }
        }
    });

    test('set sort to the field already in effect changes nothing, order included (DK-41, K1-01)', () => {
        for (const sort of SORT_FIELDS) {
            for (const start of ['ascending', 'descending']) {
                const v = [{path: '/d', sort, order: start, 'x-k': 'kept'}];
                const out = editStacks(v, {kind: 'set-sort', path: '/d', sort}, ENV);
                assert.deepEqual(out, v, `${sort} again from ${start}`);
            }
        }
        // Oldest-first Downloads stays oldest first when Date Created is chosen again.
        const dl = editStacks([{...BASE[0], order: 'ascending'}], {kind: 'set-sort', path: DL, sort: 'date-created'}, ENV);
        assert.equal(dl[0].order, 'ascending');
        // The field in effect by default (no stored sort) counts as already chosen.
        const implicit = [{path: '/d', order: 'descending'}];
        assert.deepEqual(editStacks(implicit, {kind: 'set-sort', path: '/d', sort: 'name'}, ENV), implicit);
        // An unknown stored sort reads as the default, so the default is already in effect.
        const unknown = [{path: '/d', sort: 'size', order: 'descending'}];
        assert.deepEqual(editStacks(unknown, {kind: 'set-sort', path: '/d', sort: 'name'}, ENV), unknown);
        assert.deepEqual(editStacks(unknown, {kind: 'set-sort', path: '/d', sort: 'kind'}, ENV),
            [{path: '/d', sort: 'kind', order: 'ascending'}]);
    });

    test('date to Name never inherits newest first', () => {
        const out = editStacks(BASE, {kind: 'set-sort', path: DL, sort: 'name'}, ENV);
        assert.equal(out[0].order, 'ascending');
        assert.equal(parseStacks(out, ENV)[0].order, 'ascending');
    });

    test('set order changes only the order', () => {
        const out = editStacks(BASE, {kind: 'set-order', path: DL, order: 'ascending'}, ENV);
        assert.deepEqual(out[0], {...BASE[0], order: 'ascending'});
        assert.deepEqual(out.slice(1), BASE.slice(1));
    });

    test('set display and set view change only their field, writing it when it was missing', () => {
        const d = editStacks(BASE, {kind: 'set-display', path: '/home/u/Documents', display: 'stack'}, ENV);
        assert.deepEqual(d[1], {path: '/home/u/Documents', 'x-b': '2', display: 'stack'});
        const w = editStacks(BASE, {kind: 'set-view', path: '/srv/media', view: 'fan'}, ENV);
        assert.deepEqual(w[3], {path: '/srv/media/', view: 'fan'});
        for (const out of [d, w]) assert.deepEqual(out.filter((_, i) => i !== 1 && i !== 3), [BASE[0], BASE[2]]);
    });

    test('the token, unknown fields and other entries are kept', () => {
        const out = editStacks(BASE, {kind: 'set-view', path: DL, view: 'grid'}, ENV);
        assert.equal(out[0].path, 'xdg:download');
        assert.equal(out[0]['x-a'], '1');
        assert.deepEqual(out.slice(1), BASE.slice(1));
    });

    test('only the shown entry of a folder is changed, not its ignored duplicate', () => {
        const v = [{path: 'xdg:download'}, {path: DL, view: 'list'}];
        const out = editStacks(v, {kind: 'set-view', path: DL, view: 'grid'}, ENV);
        assert.deepEqual(out, [{path: 'xdg:download', view: 'grid'}, {path: DL, view: 'list'}]);
    });

    test('a folder that is not shown, or a value outside the choices, changes nothing', () => {
        const edits: StackEdit[] = [
            {kind: 'set-sort', path: '/nope', sort: 'kind'},
            {kind: 'set-sort', path: DL, sort: 'size' as SortField},
            {kind: 'set-order', path: DL, order: 'up' as never},
            {kind: 'set-display', path: DL, display: 'pile' as never},
            {kind: 'set-view', path: DL, view: 'automatic' as never},
            {kind: 'set-view', path: '/srv/media/', view: 'fan'},
        ];
        for (const e of edits) assert.deepEqual(editStacks(BASE, e, ENV), BASE, JSON.stringify(e));
    });

    test('edits return fresh entries and never change their input', () => {
        const copy = JSON.parse(JSON.stringify(BASE));
        const out = editStacks(BASE, {kind: 'set-order', path: DL, order: 'ascending'}, ENV);
        assert.deepEqual(BASE, copy);
        assert.ok(out !== BASE && out.every((e, i) => e !== BASE[i]));
    });
});

describe('stack edits: add', () => {
    test('a new folder is appended normalized with its defaults written out', () => {
        const out = editStacks(BASE, {kind: 'add', path: '/home/u/Pictures/'}, ENV);
        assert.deepEqual(out.slice(0, 4), BASE);
        assert.deepEqual(out[4], {path: '/home/u/Pictures', sort: 'name', order: 'ascending', display: 'folder', view: 'grid'});
        assert.deepEqual(shown(out), [DL, '/home/u/Documents', '/srv/media', '/home/u/Pictures']);
    });

    test('the download dir added by path gets Downloads\' defaults', () => {
        const out = editStacks([], {kind: 'add', path: DL}, ENV);
        assert.deepEqual(out, [{path: DL, sort: 'date-created', order: 'descending', display: 'stack', view: 'fan'}]);
    });

    test('a folder already shown (token or path) is not added again', () => {
        for (const p of [DL, `${DL}/`, '/srv/media', '/home/u//Documents']) {
            assert.deepEqual(editStacks(BASE, {kind: 'add', path: p}, ENV), BASE, p);
        }
    });

    test('a relative or empty path is not added', () => {
        for (const p of ['', 'x', '~/x', 'xdg:download']) assert.deepEqual(editStacks(BASE, {kind: 'add', path: p}, ENV), BASE);
    });

    test('to an empty or odd value', () => {
        assert.deepEqual(editStacks(null, {kind: 'add', path: '/a'}, ENV).map(e => e.path), ['/a']);
    });
});

describe('stack edits: remove', () => {
    test('removes the folder and only it; ignored entries stay', () => {
        const out = editStacks(BASE, {kind: 'remove', path: '/home/u/Documents'}, ENV);
        assert.deepEqual(out, [BASE[0], BASE[2], BASE[3]]);
    });

    test('removes its ignored duplicates too, so it does not come back', () => {
        const v = [{path: '/a'}, {path: 'xdg:download'}, {path: '/a/'}, {path: DL}];
        const out = editStacks(v, {kind: 'remove', path: DL}, ENV);
        assert.deepEqual(out, [{path: '/a'}, {path: '/a/'}]);
        assert.deepEqual(shown(out), ['/a']);
    });

    test('a folder that is not shown changes nothing', () => {
        assert.deepEqual(editStacks(BASE, {kind: 'remove', path: '/nope'}, ENV), BASE);
    });
});

describe('stack edits: move', () => {
    const V: RawStack[] = [{path: '/a'}, {path: '/b'}, {nopath: 'x'}, {path: '/c'}, {path: '/d'}];

    test('moves to every position among the shown stacks', () => {
        const want: Record<number, string[]> = {
            0: ['/c', '/a', '/b', '/d'], 1: ['/a', '/c', '/b', '/d'], 2: ['/a', '/b', '/c', '/d'],
            3: ['/a', '/b', '/d', '/c'],
        };
        for (const [to, order] of Object.entries(want)) {
            assert.deepEqual(shown(editStacks(V, {kind: 'move', path: '/c', to: Number(to)}, ENV)), order, `to ${to}`);
        }
    });

    test('positions past the end, negative or fractional are clamped', () => {
        assert.deepEqual(shown(editStacks(V, {kind: 'move', path: '/a', to: 99}, ENV)), ['/b', '/c', '/d', '/a']);
        assert.deepEqual(shown(editStacks(V, {kind: 'move', path: '/d', to: -3}, ENV)), ['/d', '/a', '/b', '/c']);
        assert.deepEqual(shown(editStacks(V, {kind: 'move', path: '/d', to: 1.7}, ENV)), ['/a', '/d', '/b', '/c']);
        assert.deepEqual(shown(editStacks(V, {kind: 'move', path: '/a', to: Number.NaN}, ENV)), ['/b', '/c', '/d', '/a']);
    });

    test('keeps every entry, ignored ones included, and the moved entry\'s fields', () => {
        const v = [{path: '/a', view: 'list', 'x': 'y'}, ...V.slice(1)];
        const out = editStacks(v, {kind: 'move', path: '/a', to: 3}, ENV);
        assert.equal(out.length, v.length);
        assert.ok(out.some(e => e.nopath === 'x'));
        assert.deepEqual(out.find(e => e.path === '/a'), {path: '/a', view: 'list', 'x': 'y'});
    });

    test('takes ignored duplicates along, the shown entry still first', () => {
        const v = [{path: '/a', view: 'list'}, {path: '/b'}, {path: '/a/', view: 'fan'}, {path: '/c'}];
        const out = editStacks(v, {kind: 'move', path: '/a', to: 2}, ENV);
        assert.deepEqual(out, [{path: '/b'}, {path: '/c'}, {path: '/a', view: 'list'}, {path: '/a/', view: 'fan'}]);
        assert.equal(parseStacks(out, ENV).find(e => e.resolvedPath === '/a')?.view, 'list');
    });

    test('moving to its own place, or a folder that is not shown, keeps the list', () => {
        assert.deepEqual(shown(editStacks(V, {kind: 'move', path: '/b', to: 1}, ENV)), ['/a', '/b', '/c', '/d']);
        assert.deepEqual(editStacks(V, {kind: 'move', path: '/nope', to: 0}, ENV), V);
    });
});

describe('stack edits: sameStacks', () => {
    test('equal lists, field order aside', () => {
        assert.equal(sameStacks([{a: '1', b: '2'}], [{b: '2', a: '1'}]), true);
        assert.equal(sameStacks([], []), true);
    });

    test('different values, fields, lengths or order', () => {
        assert.equal(sameStacks([{a: '1'}], [{a: '2'}]), false);
        assert.equal(sameStacks([{a: '1'}], [{a: '1', b: '1'}]), false);
        assert.equal(sameStacks([{a: '1', b: '1'}], [{a: '1', c: '1'}]), false);
        assert.equal(sameStacks([{a: '1'}], []), false);
        assert.equal(sameStacks([{a: '1'}, {a: '2'}], [{a: '2'}, {a: '1'}]), false);
    });

    test('a no-op edit is the same list', () => {
        assert.equal(sameStacks(editStacks(BASE, {kind: 'remove', path: '/nope'}, ENV), BASE), true);
    });
});
