// What the program is told the dock holds: tiles, faces, pages, config.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {encodeHost} from '../src/dock/protocol-host.js';
import type {Item} from '../src/dock/protocol-page.js';
import {MAX_LINE_BYTES} from '../src/dock/protocol.js';
import {appTile, configOf, FACE_BOX, faceOf, fileDoes, fitPage, pageOf} from '../src/dock/tiles-model.js';
import {glyphRect} from '../src/dock/stacks/apps-model.js';
import {pileLayers} from '../src/dock/stacks/pile.js';
import {EMPTY_LABEL, LOADING_LABEL} from '../src/dock/stacks/list-model.js';

const look = {name: 'Files', icon: '/i/files.png', state: 'running' as const, fitId: 'org.gnome.Nautilus.desktop', files: true, drag: 'pinned' as const};

describe('dock host tiles: app tiles', () => {
    test('normalized unless the skip list names it (with or without .desktop)', () => {
        assert.deepEqual(appTile('app:org.gnome.Nautilus.desktop', look, []), {
            kind: 'app', key: 'app:org.gnome.Nautilus.desktop', name: 'Files', icon: '/i/files.png', state: 'running',
            normalize: true, files: true, drag: 'pinned',
        });
        assert.equal(appTile('k', look, ['org.gnome.Nautilus']).normalize, false);
        assert.equal(appTile('k', look, ['org.gnome.Nautilus.desktop']).normalize, false);
        assert.equal(appTile('trash', {...look, fitId: 'trash'}, ['trash']).normalize, false);
        assert.equal(appTile('k', look, ['other']).normalize, true);
    });

    test('every tile encodes', () => {
        const t = appTile('app:x', {...look, name: '', icon: ''}, []);
        assert.ok(encodeHost({type: 'tiles', tiles: [t, {kind: 'separator', key: 's'}]}).ok);
    });
});

describe('dock host tiles: faces', () => {
    const path = (name: string) => (name === 'missing' ? '' : `/icons/${name}.png`);
    const fallback = {folder: '/icons/folder.png', item: '/icons/generic.png'};

    test('a folder, with no glyph', () => {
        assert.deepEqual(faceOf({kind: 'folder', dimmed: true, icon: 'folder-download', glyph: null}, path, fallback),
            {kind: 'icon', icon: '/icons/folder-download.png', glyph: null, dimmed: true});
    });

    test('the Applications folder: the glyph where the in-shell tile puts it', () => {
        const face = faceOf({kind: 'folder', dimmed: false, icon: 'folder', glyph: 'grid'}, path, fallback);
        assert.deepEqual(face, {kind: 'icon', icon: '/icons/folder.png', dimmed: false,
            glyph: {icon: '/icons/grid.png', ...glyphRect(FACE_BOX), rotation: 0}});
    });

    test('a missing icon falls back', () => {
        const face = faceOf({kind: 'folder', dimmed: false, icon: 'missing', glyph: null}, path, fallback);
        assert.equal(face.kind === 'icon' && face.icon, fallback.folder);
    });

    test('a pile: the in-shell pile\'s layers, back to front, each its item\'s icon', () => {
        const face = faceOf({kind: 'pile', dimmed: false, icons: ['a', 'missing', 'c']}, path, fallback);
        assert.equal(face.kind, 'pile');
        const layers = pileLayers(3, FACE_BOX);
        assert.deepEqual(face.kind === 'pile' && face.layers, layers.map(({item, ...at}) =>
            ({icon: ['/icons/a.png', fallback.item, '/icons/c.png'][item], ...at})));
        assert.ok(encodeHost({type: 'tiles', tiles: [{kind: 'stack', key: 'stack:x', name: 'x', face, drag: 'stack'}]}).ok);
    });

    test('an empty pile is an empty list of layers', () => {
        assert.deepEqual(faceOf({kind: 'pile', dimmed: false, icons: []}, path, fallback), {kind: 'pile', layers: [], dimmed: false});
    });
});

describe('dock host tiles: config', () => {
    const settings = (mag: number, size = 48, dots = true, anim = false, opacity = 55, grid = 82) => ({
        get_int: (k: string) => (k === 'dock-magnification' ? mag : k === 'dock-icon-size' ? size : k === 'dock-opacity' ? opacity : k === 'dock-grid-opacity' ? grid : 0),
        get_boolean: (k: string) => (k === 'dock-show-indicators' ? dots : k === 'dock-animate-opening' ? anim : false),
    });

    test('its numbers clamped as the dock clamps them', () => {
        assert.deepEqual(configOf(settings(88)), {iconSize: 48, magnification: 88, showIndicators: true, animateOpening: false, opacity: 55, gridOpacity: 82});
        assert.equal(configOf(settings(88, 48, true, true, 140)).opacity, 100);
        assert.equal(configOf(settings(88, 48, true, true, -1)).opacity, 0);
        assert.equal(configOf(settings(88, 48, true, true, 55, 140)).gridOpacity, 100);
        assert.equal(configOf(settings(88, 0)).iconSize, 16);
        assert.equal(configOf(settings(88, 64)).iconSize, 64);
        assert.equal(configOf(settings(88, 500)).iconSize, 128);
        assert.equal(configOf(settings(0)).magnification, 0);
        assert.equal(configOf(settings(3)).magnification, 16);
        assert.equal(configOf(settings(500)).magnification, 128);
        assert.equal(configOf(settings(-4)).magnification, 0);
        for (const m of [0, 3, 16, 88, 128, 500]) assert.ok(encodeHost({type: 'config', ...configOf(settings(m, 64))}).ok);
    });
});

describe('dock host tiles: pages', () => {
    const head = {key: 'stack:/d', title: 'Downloads', uri: 'file:///d', kind: 'folder' as const};
    const items = (n: number, label = 'x'): Item[] =>
        Array.from({length: n}, (_, i) => ({id: `file:///d/${i}`, label, icon: '', does: 'open', fit: true}));

    test('ready: its items and how many in all', () => {
        assert.deepEqual(pageOf(head, 'ready', items(2), 5), {...head, usable: true, note: null, total: 5, items: items(2)});
        assert.equal(pageOf(head, 'ready', items(3), 1).total, 3, 'never fewer than the items');
    });

    test('empty: the in-shell dock\'s note', () => {
        assert.equal(pageOf(head, 'ready', [], 0).note, EMPTY_LABEL);
    });

    test('loading is usable with its note; a folder that is not there is not, and lists nothing', () => {
        assert.deepEqual(pageOf(head, 'loading', items(2), 2), {...head, usable: true, note: LOADING_LABEL, total: 0, items: []});
        for (const status of ['not-found', 'not-folder', 'unreadable'] as const) {
            const p = pageOf(head, status, items(2), 2);
            assert.equal(p.usable, false);
            assert.ok(p.note && p.note.length > 0);
            assert.deepEqual(p.items, []);
            assert.ok(encodeHost({type: 'stack', view: 'fan', display: 'stack', page: p}).ok);
        }
    });

    test('what a file does', () => {
        assert.equal(fileDoes({directory: false, symlink: false, contentType: 'text/plain'}), 'open');
        assert.equal(fileDoes({directory: true, symlink: false, contentType: 'inode/directory'}), 'folder');
        assert.equal(fileDoes({directory: true, symlink: true, contentType: 'inode/directory'}), 'folder');
        assert.equal(fileDoes({directory: false, symlink: true, contentType: 'inode/symlink'}), 'nothing');
    });

    test('a page that fits is sent whole', () => {
        const p = pageOf(head, 'ready', items(10), 10);
        assert.equal(fitPage(p, 'grid', 'folder'), p);
    });

    test('a page past the line cap: as many items as fit, the same total', () => {
        const label = 'é'.repeat(20_000);
        const p = pageOf(head, 'ready', items(1000, label), 1000);
        assert.equal(encodeHost({type: 'stack', view: 'grid', display: 'folder', page: p}).ok, false);
        const fitted = fitPage(p, 'grid', 'folder');
        assert.equal(fitted.total, 1000);
        assert.ok(fitted.items.length > 0 && fitted.items.length < 1000);
        assert.ok(encodeHost({type: 'stack', view: 'grid', display: 'folder', page: fitted}).ok);
        const more = {...fitted, items: p.items.slice(0, fitted.items.length + 1)};
        assert.equal(encodeHost({type: 'stack', view: 'grid', display: 'folder', page: more}).ok, false, 'the most that fit');
        const line = encodeHost({type: 'stack', view: 'grid', display: 'folder', page: fitted});
        assert.ok(line.ok && new TextEncoder().encode(line.line).length <= MAX_LINE_BYTES);
    });

    test('a page whose title alone is too long: no items', () => {
        const p = pageOf({...head, title: 'x'.repeat(MAX_LINE_BYTES)}, 'ready', items(3), 3);
        assert.deepEqual(fitPage(p, 'fan', 'stack').items, []);
    });
});
