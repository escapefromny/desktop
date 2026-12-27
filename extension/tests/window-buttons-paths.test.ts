import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {
    basename, DanglingLinkError, dirname, join, LinkLoopError, MAX_LINKS, normalize, resolveLinks, type Lstat,
} from '../src/window-buttons/paths.js';

/** An lstat over a table of paths: a string is a symlink target, 'f' a file, 'd' a dir. */
function table(entries: Record<string, string>): (p: string) => Lstat {
    return p => {
        if (p === '/') return {kind: 'dir'};
        const e = entries[p];
        if (e === undefined) return {kind: 'missing'};
        if (e === 'f') return {kind: 'file'};
        if (e === 'd') return {kind: 'dir'};
        return {kind: 'symlink', target: e.slice(2)};
    };
}

const base = {'/h': 'd', '/h/.config': 'd', '/h/.config/gtk-4.0': 'd'};

describe('path helpers', () => {
    test('join collapses separators', () => {
        assert.equal(join('/a/', '/b', 'c'), '/a/b/c');
        assert.equal(join('/a', '', 'b'), '/a/b');
    });

    test('dirname and basename', () => {
        assert.equal(dirname('/a/b/c'), '/a/b');
        assert.equal(dirname('/a'), '/');
        assert.equal(dirname('/a/b/'), '/a');
        assert.equal(basename('/a/b/c'), 'c');
        assert.equal(basename('/a/b/'), 'b');
    });

    test('normalize collapses . and ..', () => {
        assert.equal(normalize('/a/./b/../c//d'), '/a/c/d');
        assert.equal(normalize('/../a'), '/a');
    });
});

describe('resolveLinks', () => {
    test('a regular file resolves to itself', () => {
        const r = resolveLinks('/h/.config/gtk-4.0/gtk.css', table({...base, '/h/.config/gtk-4.0/gtk.css': 'f'}));
        assert.deepEqual(r, {path: '/h/.config/gtk-4.0/gtk.css', kind: 'file'});
    });

    test('a missing file resolves to where it would be created', () => {
        const r = resolveLinks('/h/.config/gtk-4.0/gtk.css', table(base));
        assert.deepEqual(r, {path: '/h/.config/gtk-4.0/gtk.css', kind: 'missing'});
    });

    test('a missing parent directory gives missing', () => {
        const r = resolveLinks('/h/.config/gtk-3.0/gtk.css', table(base));
        assert.deepEqual(r, {path: '/h/.config/gtk-3.0/gtk.css', kind: 'missing'});
    });

    test('an absolute link is followed', () => {
        const r = resolveLinks('/h/.config/gtk-4.0/gtk.css', table({
            ...base, '/h/.config/gtk-4.0/gtk.css': '->/dots/gtk.css', '/dots': 'd', '/dots/gtk.css': 'f',
        }));
        assert.deepEqual(r, {path: '/dots/gtk.css', kind: 'file'});
    });

    test('a relative link is taken from the link\'s directory', () => {
        const r = resolveLinks('/h/.config/gtk-4.0/gtk.css', table({
            ...base, '/h/.config/gtk-4.0/gtk.css': '->../../dots/gtk4.css', '/h/dots': 'd', '/h/dots/gtk4.css': 'f',
        }));
        assert.deepEqual(r, {path: '/h/dots/gtk4.css', kind: 'file'});
    });

    test('a chain of links is followed to the end', () => {
        const r = resolveLinks('/h/.config/gtk-4.0/gtk.css', table({
            ...base,
            '/h/.config/gtk-4.0/gtk.css': '->a.css',
            '/h/.config/gtk-4.0/a.css': '->/dots/b.css',
            '/dots': 'd',
            '/dots/b.css': '->../real/c.css',
            '/real': 'd',
            '/real/c.css': 'f',
        }));
        assert.deepEqual(r, {path: '/real/c.css', kind: 'file'});
    });

    test('a symlinked directory is followed, and relative targets start from its real place', () => {
        // gtk-4.0 -> /dots/gtk4; gtk.css -> ../shared.css means /dots/shared.css.
        const r = resolveLinks('/h/.config/gtk-4.0/gtk.css', table({
            '/h': 'd', '/h/.config': 'd', '/h/.config/gtk-4.0': '->/dots/gtk4',
            '/dots': 'd', '/dots/gtk4': 'd', '/dots/gtk4/gtk.css': '->../shared.css', '/dots/shared.css': 'f',
        }));
        assert.deepEqual(r, {path: '/dots/shared.css', kind: 'file'});
    });

    test('a dangling link throws', () => {
        assert.throws(() => resolveLinks('/h/.config/gtk-4.0/gtk.css', table({
            ...base, '/h/.config/gtk-4.0/gtk.css': '->/gone/gtk.css',
        })), DanglingLinkError);
    });

    test('a chain ending nowhere throws', () => {
        assert.throws(() => resolveLinks('/h/.config/gtk-4.0/gtk.css', table({
            ...base, '/h/.config/gtk-4.0/gtk.css': '->a.css', '/h/.config/gtk-4.0/a.css': '->b.css',
        })), DanglingLinkError);
    });

    test('a dangling directory link throws', () => {
        assert.throws(() => resolveLinks('/h/.config/gtk-4.0/gtk.css', table({
            '/h': 'd', '/h/.config': 'd', '/h/.config/gtk-4.0': '->/gone',
        })), DanglingLinkError);
    });

    test('a loop throws instead of spinning', () => {
        assert.throws(() => resolveLinks('/h/a', table({'/h': 'd', '/h/a': '->b', '/h/b': '->a'})), LinkLoopError);
    });

    test('a chain of exactly MAX_LINKS links resolves', () => {
        const t: Record<string, string> = {'/h': 'd'};
        for (let i = 0; i < MAX_LINKS; i++) t[`/h/l${i}`] = `->l${i + 1}`;
        t[`/h/l${MAX_LINKS}`] = 'f';
        assert.deepEqual(resolveLinks('/h/l0', table(t)), {path: `/h/l${MAX_LINKS}`, kind: 'file'});
        t[`/h/l${MAX_LINKS}`] = `->l${MAX_LINKS + 1}`;
        t[`/h/l${MAX_LINKS + 1}`] = 'f';
        assert.throws(() => resolveLinks('/h/l0', table(t)), LinkLoopError);
    });
});
