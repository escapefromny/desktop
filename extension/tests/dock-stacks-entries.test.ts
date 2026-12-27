// Reading `dock-stacks` (DK-40): every field present, missing and unknown,
// the download token and the same folder by path, entries without a path,
// duplicates, odd shapes from a hand-edited value, and path normalization.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {
    findStack, isDownloadDir, normalizePath, parseStacks, rawStacks, readEntry, resolveStackPath,
} from '../src/dock/stacks/entries.js';
import type {StackEnv} from '../src/dock/stacks/entries.js';
import {folderDefaults, SORT_FIELDS, SORT_ORDERS, STACK_DISPLAYS, STACK_VIEWS} from '../src/dock/stacks/keys.js';

const ENV: StackEnv = {downloadDir: '/home/u/Downloads'};
const NO_DL: StackEnv = {downloadDir: null};
const paths = (v: unknown, env = ENV) => parseStacks(v, env).map(e => e.resolvedPath);

describe('stack entries: fields', () => {
    test('every known value of every field is read as stored', () => {
        for (const sort of SORT_FIELDS) for (const order of SORT_ORDERS) {
            for (const display of STACK_DISPLAYS) for (const view of STACK_VIEWS) {
                const [e] = parseStacks([{path: '/d', sort, order, display, view}], ENV);
                assert.deepEqual([e.sort, e.order, e.display, e.view], [sort, order, display, view]);
            }
        }
    });

    test('a folder with only a path gets Name, A to Z, Folder, Grid', () => {
        const [e] = parseStacks([{path: '/home/u/Documents'}], ENV);
        assert.deepEqual(e, {path: '/home/u/Documents', resolvedPath: '/home/u/Documents', downloads: false,
            index: 0, sort: 'name', order: 'ascending', display: 'folder', view: 'grid'});
    });

    test('the download token with only a path gets Downloads\' defaults', () => {
        const [e] = parseStacks([{path: 'xdg:download'}], ENV);
        assert.deepEqual(e, {path: 'xdg:download', resolvedPath: '/home/u/Downloads', downloads: true,
            index: 0, ...folderDefaults(true)});
    });

    test('the download dir by its path is Downloads too, and keeps the path as stored', () => {
        const [e] = parseStacks([{path: '/home/u/Downloads/'}], ENV);
        assert.equal(e.downloads, true);
        assert.equal(e.path, '/home/u/Downloads/');
        assert.equal(e.resolvedPath, '/home/u/Downloads');
        assert.equal(e.sort, 'date-created');
        assert.equal(e.view, 'fan');
    });

    test('unknown values (wrong case, empty, other words) fall back field by field', () => {
        const [e] = parseStacks([{path: '/d', sort: 'Name', order: 'up', display: '', view: 'automatic'}], ENV);
        assert.deepEqual([e.sort, e.order, e.display, e.view], ['name', 'ascending', 'folder', 'grid']);
        const [d] = parseStacks([{path: 'xdg:download', sort: 'size', display: 'stack', view: 'cover'}], ENV);
        assert.deepEqual([d.sort, d.order, d.display, d.view], ['date-created', 'descending', 'stack', 'fan']);
    });

    test('a missing order follows the entry\'s own sort field, not the folder', () => {
        assert.equal(parseStacks([{path: '/d', sort: 'date-modified'}], ENV)[0].order, 'descending');
        assert.equal(parseStacks([{path: '/d', sort: 'kind'}], ENV)[0].order, 'ascending');
        assert.equal(parseStacks([{path: 'xdg:download', sort: 'name'}], ENV)[0].order, 'ascending');
        assert.equal(parseStacks([{path: 'xdg:download', sort: 'name', order: 'descending'}], ENV)[0].order,
            'descending');
    });

    test('a present value always wins over the default', () => {
        const [e] = parseStacks([{path: 'xdg:download', sort: 'kind', order: 'descending', display: 'folder',
            view: 'list'}], ENV);
        assert.deepEqual([e.sort, e.order, e.display, e.view], ['kind', 'descending', 'folder', 'list']);
    });
});

describe('stack entries: which entries are shown', () => {
    test('stored order is dock order, and index is the stored position', () => {
        const v = [{path: '/b'}, {path: '/a'}, {path: 'xdg:download'}];
        assert.deepEqual(paths(v), ['/b', '/a', '/home/u/Downloads']);
        assert.deepEqual(parseStacks(v, ENV).map(e => e.index), [0, 1, 2]);
    });

    test('entries with no usable path are left out; the rest keep their stored index', () => {
        const v = [{sort: 'name'}, {path: ''}, {path: 'relative/dir'}, {path: '~/Music'}, {path: 'xdg:music'},
            {path: '/ok'}];
        assert.deepEqual(parseStacks(v, ENV).map(e => [e.resolvedPath, e.index]), [['/ok', 5]]);
    });

    test('the token with no download dir is left out; a plain path still reads', () => {
        assert.deepEqual(paths([{path: 'xdg:download'}, {path: '/home/u/Downloads'}], NO_DL), ['/home/u/Downloads']);
        assert.equal(parseStacks([{path: '/home/u/Downloads'}], NO_DL)[0].downloads, false);
    });

    test('a second entry for the same folder is left out: token and path, or the same path written twice', () => {
        const v = [{path: 'xdg:download', view: 'grid'}, {path: '/home/u/Downloads', view: 'list'},
            {path: '/x//y/'}, {path: '/x/./y'}];
        const shown = parseStacks(v, ENV);
        assert.deepEqual(shown.map(e => [e.resolvedPath, e.index, e.view]),
            [['/home/u/Downloads', 0, 'grid'], ['/x/y', 2, 'grid']]);
    });

    test('a path before the token wins over the token', () => {
        const shown = parseStacks([{path: '/home/u/Downloads', view: 'list'}, {path: 'xdg:download'}], ENV);
        assert.deepEqual(shown.map(e => [e.path, e.view]), [['/home/u/Downloads', 'list']]);
    });

    test('values that are not an array read as no stacks', () => {
        for (const v of [null, undefined, 'x', 3, {path: '/a'}]) assert.deepEqual(parseStacks(v, ENV), []);
    });

    test('non-dictionary entries and non-string fields are ignored', () => {
        const v = [null, 'x', ['path', '/a'], {path: 7}, {path: '/b', sort: 1, view: 'list'}];
        assert.deepEqual(rawStacks(v), [{}, {}, {}, {}, {path: '/b', view: 'list'}]);
        const [e] = parseStacks(v, ENV);
        assert.deepEqual([e.resolvedPath, e.index, e.sort, e.view], ['/b', 4, 'name', 'list']);
    });

    test('extra fields are kept by rawStacks and do not disturb reading', () => {
        const v = [{path: '/a', 'x-future': 'yes', sort: 'kind'}];
        assert.deepEqual(rawStacks(v), [{path: '/a', 'x-future': 'yes', sort: 'kind'}]);
        assert.equal(parseStacks(v, ENV)[0].sort, 'kind');
    });

    test('reading does not change the value it was given', () => {
        const v = [{path: '/a'}, {path: '/a'}, {}];
        const copy = JSON.parse(JSON.stringify(v));
        parseStacks(v, ENV);
        rawStacks(v);
        assert.deepEqual(v, copy);
    });

    test('findStack finds the shown entry for a resolved path', () => {
        const v = [{path: 'xdg:download', view: 'grid'}, {path: '/home/u/Downloads', view: 'list'}];
        assert.equal(findStack(v, '/home/u/Downloads', ENV)?.view, 'grid');
        assert.equal(findStack(v, '/nope', ENV), null);
    });
});

describe('stack entries: paths', () => {
    test('normalizePath', () => {
        const cases: [string, string | null][] = [
            ['/', '/'], ['//', '/'], ['/a/', '/a'], ['/a//b', '/a/b'], ['/a/./b/.', '/a/b'],
            ['/a/../b', '/a/../b'], ['a/b', null], ['', null], ['./a', null], ['~/a', null],
            ['/with space/é', '/with space/é'],
        ];
        for (const [p, want] of cases) assert.equal(normalizePath(p), want, p);
    });

    test('resolveStackPath: token, path, nonsense', () => {
        assert.equal(resolveStackPath('xdg:download', ENV), '/home/u/Downloads');
        assert.equal(resolveStackPath('xdg:download', {downloadDir: '/home/u/Downloads/'}), '/home/u/Downloads');
        assert.equal(resolveStackPath('xdg:download', {downloadDir: 'relative'}), null);
        assert.equal(resolveStackPath('xdg:download', NO_DL), null);
        assert.equal(resolveStackPath('/p', NO_DL), '/p');
        assert.equal(resolveStackPath(undefined, ENV), null);
        assert.equal(resolveStackPath(5, ENV), null);
    });

    test('isDownloadDir compares normalized paths', () => {
        assert.equal(isDownloadDir('/home/u/Downloads', {downloadDir: '/home/u//Downloads/'}), true);
        assert.equal(isDownloadDir('/home/u/Downloads', NO_DL), false);
        assert.equal(isDownloadDir('/home/u', ENV), false);
    });

    test('readEntry reads one entry without the duplicate check', () => {
        assert.equal(readEntry({path: '/a'}, 3, ENV)?.index, 3);
        assert.equal(readEntry({}, 0, ENV), null);
    });
});
