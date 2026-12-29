// What the host carries out of the program's messages: only what still
// makes sense against what it last sent (tiles, menus, pages).

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {canonical, commandsIn, MAX_DROPPED_FILES, Sent} from '../src/dock/checks.js';
import type {HostMessage} from '../src/dock/protocol-host.js';
import type {Item, MenuEntry, Page} from '../src/dock/protocol-page.js';
import type {Drag, Tile} from '../src/dock/protocol-tiles.js';
import type {Json} from '../src/dock/protocol.js';
import {appMenu} from '../src/dock/menu-model.js';

const app = (key: string, files = true, drag: Drag = 'pinned'): Tile =>
    ({kind: 'app', key, name: key, icon: '', state: 'stopped', normalize: true, files, drag});
const stackTile = (key: string): Tile =>
    ({kind: 'stack', key, name: key, face: {kind: 'icon', icon: '', glyph: null, dimmed: false}, drag: 'stack'});
const item = (id: string, does: Item['does']): Item => ({id, label: id, icon: '', does, fit: true});
const page = (key: string, items: Item[], uri: string | null = 'file:///d'): Page =>
    ({key, title: key, uri, kind: 'folder', usable: true, note: null, total: items.length, items});
const stack = (p: Page): HostMessage => ({type: 'stack', view: 'grid', display: 'folder', page: p});
const tiles = (...t: Tile[]): HostMessage => ({type: 'tiles', tiles: t});

const MENU: MenuEntry[] = [
    {kind: 'title', label: 'Files'},
    {kind: 'item', label: 'Open', command: {kind: 'open'}},
    {kind: 'separator'},
    {kind: 'submenu', label: 'Options', items: [
        {kind: 'item', label: 'Keep', command: {kind: 'toggle-keep'}, checked: true},
        {kind: 'item', label: 'Window', command: {kind: 'activate-window', window: 7}},
    ]},
];

function sent(...ms: HostMessage[]): Sent {
    const s = new Sent();
    for (const m of ms) s.sent(m);
    return s;
}

describe('dock host checks: canonical JSON and menu commands', () => {
    test('key order does not matter; values do', () => {
        assert.equal(canonical({a: 1, b: [2, {d: 3, c: null}]}), canonical({b: [2, {c: null, d: 3}], a: 1}));
        assert.notEqual(canonical({a: 1}), canonical({a: '1'}));
        assert.notEqual(canonical([1, 2]), canonical([2, 1]));
    });

    test('every command, submenus included, in order', () => {
        const expected: Json[] = [{kind: 'open'}, {kind: 'toggle-keep'}, {kind: 'activate-window', window: 7}];
        assert.deepEqual(commandsIn(MENU), expected.map(c => canonical(c)));
    });

    test('the in-shell dock\'s app menu yields its commands', () => {
        const entries = appMenu({
            name: 'A', state: 'running', windows: [{id: 3, title: 't', focused: false}, {id: 4, title: 'u', focused: true}], actions: [{id: 'new', name: 'New'}],
            pinned: true, hasDesktopFile: true, favoritesWritable: true, openAtLogin: false,
        });
        assert.ok(commandsIn(entries).includes(canonical({kind: 'activate-window', window: 3})));
        assert.ok(commandsIn(entries).includes(canonical({kind: 'launch-action', action: 'new'})));
    });
});

describe('dock host checks: what is carried out', () => {
    test('nothing before any tiles; show-apps always', () => {
        const s = new Sent();
        assert.match(s.check({type: 'click', key: 'app:a'})!, /not a tile/);
        assert.match(s.check({type: 'ask-menu', key: 'app:a'})!, /not a tile/);
        assert.equal(s.check({type: 'show-apps'}), null);
    });

    test('clicks and menus on tiles that are there', () => {
        const s = sent(tiles(app('app:a'), {kind: 'separator', key: 'separator:trash'}));
        assert.equal(s.check({type: 'click', key: 'app:a'}), null);
        assert.equal(s.check({type: 'ask-menu', key: 'app:a'}), null);
        assert.notEqual(s.check({type: 'click', key: 'app:b'}), null);
        s.sent(tiles(app('app:b')));
        assert.notEqual(s.check({type: 'click', key: 'app:a'}), null, 'a tile that went');
    });

    test('a command only from the last menu for that key', () => {
        const s = sent(tiles(app('app:a'), app('app:b')), {type: 'menu', key: 'app:a', entries: MENU});
        assert.equal(s.check({type: 'command', key: 'app:a', command: {window: 7, kind: 'activate-window'}}), null);
        assert.notEqual(s.check({type: 'command', key: 'app:a', command: {kind: 'activate-window', window: 8}}), null);
        assert.notEqual(s.check({type: 'command', key: 'app:a', command: {kind: 'quit'}}), null, 'never offered');
        assert.notEqual(s.check({type: 'command', key: 'app:b', command: {kind: 'open'}}), null, 'another key\'s menu');
        s.sent({type: 'menu', key: 'app:a', entries: [{kind: 'item', label: 'Quit', command: {kind: 'quit'}}]});
        assert.notEqual(s.check({type: 'command', key: 'app:a', command: {kind: 'open'}}), null, 'an older menu');
        assert.equal(s.check({type: 'command', key: 'app:a', command: {kind: 'quit'}}), null);
        s.sent(tiles(app('app:b')));
        s.sent(tiles(app('app:a')));
        assert.notEqual(s.check({type: 'command', key: 'app:a', command: {kind: 'quit'}}), null, 'its tile went and came back');
    });

    test('items: only one sent in that stack\'s last page or its open folder, doing that', () => {
        const s = sent(tiles(stackTile('stack:/d'), app('app:a')),
            stack(page('stack:/d', [item('file:///d/a', 'open'), item('file:///d/sub', 'folder'), item('file:///d/link', 'nothing')])));
        assert.equal(s.check({type: 'open-item', key: 'stack:/d', id: 'file:///d/a'}), null);
        assert.notEqual(s.check({type: 'open-item', key: 'stack:/d', id: 'file:///d/sub'}), null, 'a folder is entered, not opened');
        assert.notEqual(s.check({type: 'open-item', key: 'stack:/d', id: 'file:///d/link'}), null, 'a broken link does nothing');
        assert.notEqual(s.check({type: 'open-item', key: 'stack:/d', id: 'file:///etc/passwd'}), null);
        assert.notEqual(s.check({type: 'open-item', key: 'app:a', id: 'file:///d/a'}), null, 'not a stack');
        assert.equal(s.check({type: 'enter-folder', key: 'stack:/d', uri: 'file:///d/sub', title: 'sub'}), null);
        assert.notEqual(s.check({type: 'enter-folder', key: 'stack:/d', uri: 'file:///d/a', title: 'a'}), null);
        s.sent({type: 'subfolder', page: page('stack:/d', [item('file:///d/sub/x', 'open'), item('file:///d/sub/y', 'folder')], 'file:///d/sub')});
        assert.equal(s.check({type: 'open-item', key: 'stack:/d', id: 'file:///d/sub/x'}), null);
        assert.equal(s.check({type: 'enter-folder', key: 'stack:/d', uri: 'file:///d/sub/y', title: 'y'}), null);
        assert.equal(s.check({type: 'open-item', key: 'stack:/d', id: 'file:///d/a'}), null, 'the stack\'s own page still counts');
        s.sent(stack(page('stack:/d', [])));
        assert.notEqual(s.check({type: 'open-item', key: 'stack:/d', id: 'file:///d/a'}), null, 'gone from the new page');
    });

    test('show-folder: a page\'s folder or a folder item, of any stack', () => {
        const s = sent(tiles(stackTile('stack:/d')), stack(page('stack:/d', [item('file:///d/sub', 'folder'), item('file:///d/a', 'open')])));
        assert.equal(s.check({type: 'show-folder', uri: 'file:///d'}), null);
        assert.equal(s.check({type: 'show-folder', uri: 'file:///d/sub'}), null);
        assert.notEqual(s.check({type: 'show-folder', uri: 'file:///d/a'}), null, 'a file is not a folder');
        assert.notEqual(s.check({type: 'show-folder', uri: 'file:///'}), null);
        s.sent(stack(page('stack:/d', [], null)));
        assert.notEqual(s.check({type: 'show-folder', uri: 'file:///d'}), null);
    });

    test('drops: on an app tile that takes files, absolute paths, a bounded number', () => {
        const s = sent(tiles(app('app:a'), app('trash', false), {kind: 'separator', key: 's'}));
        assert.equal(s.check({type: 'drop-files', key: 'app:a', files: ['/home/x/a.txt']}), null);
        assert.notEqual(s.check({type: 'drop-files', key: 'trash', files: ['/a']}), null);
        assert.notEqual(s.check({type: 'drop-files', key: 's', files: ['/a']}), null);
        assert.notEqual(s.check({type: 'drop-files', key: 'app:a', files: []}), null);
        assert.notEqual(s.check({type: 'drop-files', key: 'app:a', files: ['relative']}), null);
        assert.equal(s.check({type: 'drop-files', key: 'app:a', files: Array(MAX_DROPPED_FILES).fill('/a')}), null);
        assert.notEqual(s.check({type: 'drop-files', key: 'app:a', files: Array(MAX_DROPPED_FILES + 1).fill('/a')}), null);
    });

    test('reset forgets everything: a new program starts from nothing', () => {
        const s = sent(tiles(app('app:a'), stackTile('stack:/d')), {type: 'menu', key: 'app:a', entries: MENU},
            stack(page('stack:/d', [item('file:///d/a', 'open')])));
        s.reset();
        for (const m of [
            {type: 'click', key: 'app:a'}, {type: 'command', key: 'app:a', command: {kind: 'open'}},
            {type: 'open-item', key: 'stack:/d', id: 'file:///d/a'}, {type: 'show-folder', uri: 'file:///d'},
        ] as const) assert.notEqual(s.check(m), null, m.type);
        assert.equal(s.tile('app:a'), null);
    });

    test('a page for a stack that is not a tile is dropped with the next tiles', () => {
        const s = sent(stack(page('stack:/gone', [item('file:///g', 'open')])), tiles(stackTile('stack:/d')));
        s.sent(tiles(stackTile('stack:/d'), stackTile('stack:/gone')));
        assert.notEqual(s.check({type: 'open-item', key: 'stack:/gone', id: 'file:///g'}), null);
    });
});
