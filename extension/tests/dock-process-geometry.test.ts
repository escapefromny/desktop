// Where the program's dock is, as the host sees it: the reserved strip,
// the window's place, the reach, the screen message, the window roles,
// and where an app dragged onto the dock lands.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {changeFor, draggedApp, dropPlan, placeAt} from '../src/dock/drag-model.js';
import {encodeHost} from '../src/dock/protocol-host.js';
import {
    dockWidth, EDGE_MARGIN, GAP, ICON, inside, PADDING, reachOf, RESERVED, sameScreen, screenOf, SEPARATOR, SLOT,
    strutRect, windowPlace,
} from '../src/dock/reach.js';
import {roleOf} from '../src/dock/windows.js';

const app = (key: string) => ({kind: 'app' as const, key});
const sep = (key = 'separator:trash') => ({kind: 'separator' as const, key});
const monitor = {x: 1920, y: 0, width: 2560, height: 1440};

describe('dock host geometry', () => {
    test('the program\'s numbers: a 64 px band at rest', () => {
        assert.deepEqual([ICON, GAP, PADDING, EDGE_MARGIN, SEPARATOR, SLOT, RESERVED], [48, 6, 6, 4, 12, 54, 64]);
    });

    test('the dock\'s width: padding and each tile\'s slot', () => {
        assert.equal(dockWidth([]), 12);
        assert.equal(dockWidth([app('a'), app('b'), sep(), app('trash')]), 12 + 3 * 54 + 12);
        assert.equal(dockWidth([app('a'), app('b')], 64), 12 + 2 * 70);
    });

    test('the reach: centred in the frame, at its bottom; taller while magnified', () => {
        const frame = {x: 100, y: 500, width: 1000, height: 200};
        const tiles = [app('a'), app('b')];
        assert.deepEqual(reachOf(frame, tiles, false, 88), {x: 100 + (1000 - 120) / 2, y: 700 - 64, width: 120, height: 64});
        assert.deepEqual(reachOf(frame, tiles, true, 88)!.height, 64 + 40);
        assert.equal(reachOf(frame, tiles, true, 0)!.height, 64, 'no magnification: never shorter than the band (the spike made it 16)');
        assert.equal(reachOf(frame, tiles, true, 40)!.height, 64);
        assert.equal(reachOf(null, tiles, false, 88), null);
        assert.deepEqual(reachOf(frame, tiles, false, 88, 64), {x: 100 + (1000 - 152) / 2, y: 700 - 80, width: 152, height: 80});
        assert.equal(reachOf(frame, tiles, true, 88, 64)!.height, 80 + 24);
    });

    test('inside: left and top in, right and bottom out, null is nowhere', () => {
        const r = {x: 10, y: 20, width: 5, height: 5};
        assert.equal(inside(r, 10, 20), true);
        assert.equal(inside(r, 14.9, 24.9), true);
        assert.equal(inside(r, 15, 22), false);
        assert.equal(inside(r, 12, 25), false);
        assert.equal(inside(r, 9.9, 22), false);
        assert.equal(inside(null, 0, 0), false);
    });

    test('the window: along the monitor\'s bottom, its left edge on the monitor\'s', () => {
        assert.deepEqual(windowPlace(monitor, {height: 200}), {x: 1920, y: 1240});
        assert.deepEqual(windowPlace({x: 0, y: 0, width: 1280, height: 800}, {height: 800}), {x: 0, y: 0});
        assert.deepEqual(windowPlace({x: -1280, y: 200, width: 1280, height: 720}, {height: 130}), {x: -1280, y: 790});
    });

    test('a frame still sized for the old screen lands in place when the program resizes it (FX3-O1)', () => {
        // The program's resize keeps the frame's left edge and makes it the monitor's width.
        const resized = (at: {x: number; y: number}, m: {width: number}) => ({...at, width: m.width});
        // The primary rescaled 1.25 -> 1.5: 1536 logical px became 1280, the frame not yet shrunk.
        const shrunk = {x: 0, y: 0, width: 1280, height: 720};
        const wide = {width: 1536, height: 130};
        assert.deepEqual(resized(windowPlace(shrunk, wide), shrunk), {x: 0, y: 590, width: 1280});
        // The external plugged back at 1.25 to the right of the laptop: a 1280 px frame on 1536 px.
        const grown = {x: 1280, y: 0, width: 1536, height: 864};
        const narrow = {width: 1280, height: 130};
        assert.deepEqual(resized(windowPlace(grown, narrow), grown), {x: 1280, y: 734, width: 1536});
    });

    test('the strut: the band along the monitor\'s bottom', () => {
        assert.deepEqual(strutRect(monitor), {x: 1920, y: 1440 - 64, width: 2560, height: 64});
        assert.deepEqual(strutRect(monitor, 64), {x: 1920, y: 1440 - 80, width: 2560, height: 80});
    });

    test('the screen: from the monitor\'s corner, and it encodes', () => {
        const s = screenOf(monitor, {x: 1920, y: 32, width: 2560, height: 1344}, 1.25);
        assert.deepEqual(s, {width: 2560, height: 1440, scale: 1.25, work: [0, 32, 2560, 1344]});
        assert.ok(encodeHost({type: 'screen', ...s}).ok);
        assert.equal(sameScreen(s, {...s, work: [0, 32, 2560, 1344]}), true);
        assert.equal(sameScreen(s, {...s, work: [0, 0, 2560, 1344]}), false);
        assert.equal(sameScreen(s, {...s, scale: 1}), false);
        assert.equal(sameScreen(s, null), false);
        assert.equal(sameScreen(null, null), true);
    });

    test('window roles: the first top-level window is the dock; the rest are popups; others are not ours', () => {
        assert.equal(roleOf(true, false, false), 'dock');
        assert.equal(roleOf(true, true, false), 'popup');
        assert.equal(roleOf(true, false, true), 'popup', 'a popup that comes first is still a popup');
        assert.equal(roleOf(true, true, true), 'popup');
        assert.equal(roleOf(false, false, false), 'other');
        assert.equal(roleOf(false, true, true), 'other');
    });
});

describe('dock host drag: apps dropped on the dock in the overview', () => {
    const shellApp = (id: unknown, windowBacked = false) => ({app: {get_id: () => id, is_window_backed: () => windowBacked}});

    test('the dragged app, through its public `app`, or nothing', () => {
        assert.deepEqual(draggedApp(shellApp('a.desktop')), {id: 'a.desktop', windowBacked: false});
        assert.deepEqual(draggedApp(shellApp('w', true)), {id: 'w', windowBacked: true});
        for (const source of [null, undefined, {}, {app: null}, {app: {}}, {app: {get_id: 'x'}}, {metaWindow: {}},
            shellApp(''), shellApp(7), {app: {get_id: () => {
                throw new Error('gone');
            }, is_window_backed: () => false}}]) {
            assert.equal(draggedApp(source), null, JSON.stringify(source));
        }
    });

    test('places: nearest gap among the pinned tiles, clamped', () => {
        assert.equal(placeAt(-100, 3), 0);
        assert.equal(placeAt(0, 3), 0);
        assert.equal(placeAt(26, 3), 0);
        assert.equal(placeAt(28, 3), 1);
        assert.equal(placeAt(54 * 2, 3), 2);
        assert.equal(placeAt(10_000, 3), 3);
        assert.equal(placeAt(10, 0), 0);
    });

    test('what a drop changes', () => {
        assert.deepEqual(changeFor('n', -1, 2), {kind: 'add', appId: 'n', pos: 2});
        assert.equal(changeFor('a', 1, 1), null, 'before itself');
        assert.equal(changeFor('a', 1, 2), null, 'after itself');
        assert.deepEqual(changeFor('a', 1, 0), {kind: 'move', appId: 'a', pos: 0});
        assert.deepEqual(changeFor('a', 1, 3), {kind: 'move', appId: 'a', pos: 2}, 'counted without itself');
    });

    const reach = {x: 1000, y: 1000, width: 12 + 5 * 54, height: 64};
    const base = {
        app: {id: 'new.desktop', windowBacked: false}, writable: true, reach, pinned: ['a', 'b', 'c'],
        tiles: [app('app:a'), app('app:b'), app('app:c'), sep(), app('trash')],
    };

    test('the gap opens before the tile under the pointer; pinned apps follow Show Apps', () => {
        assert.deepEqual(dropPlan({...base, pointerX: 1000 + 6 + 54 + 10}), {gap: 1, change: {kind: 'add', appId: 'new.desktop', pos: 1}});
        const lead = {...base, tiles: [app('show-apps'), ...base.tiles], reach: {...reach, width: reach.width + 54}};
        assert.deepEqual(dropPlan({...lead, pointerX: 1000 + 6 + 54 + 54 + 10}), {gap: 2, change: {kind: 'add', appId: 'new.desktop', pos: 1}});
        assert.deepEqual(dropPlan({...lead, pointerX: 1000}), {gap: 1, change: {kind: 'add', appId: 'new.desktop', pos: 0}},
            'over Show Apps: first among the pinned, never before Show Apps');
    });

    test('a pinned app dropped where it is changes nothing (no gap); elsewhere it moves', () => {
        const own = {...base, app: {id: 'b', windowBacked: false}};
        assert.deepEqual(dropPlan({...own, pointerX: 1000 + 6 + 54 + 10}), {gap: 1, change: null});
        assert.deepEqual(dropPlan({...own, pointerX: 1000 + 6 + 3 * 54}), {gap: 3, change: {kind: 'move', appId: 'b', pos: 2}});
    });

    test('nothing for a window-backed app, locked favorites, no window, a non-app, or far off the dock', () => {
        assert.equal(dropPlan({...base, app: {id: 'w', windowBacked: true}, pointerX: 1100}), null);
        assert.equal(dropPlan({...base, writable: false, pointerX: 1100}), null);
        assert.equal(dropPlan({...base, reach: null, pointerX: 1100}), null);
        assert.equal(dropPlan({...base, app: null, pointerX: 1100}), null);
        assert.equal(dropPlan({...base, pointerX: 1000 - 54 - 1}), null);
        assert.notEqual(dropPlan({...base, pointerX: 1000 - 54}), null, 'a tile beyond the start is still the dock');
        assert.notEqual(dropPlan({...base, pointerX: 1000 + reach.width + 54}), null);
        assert.equal(dropPlan({...base, pointerX: 1000 + reach.width + 55}), null);
    });
});
