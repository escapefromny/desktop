// A folder stack's state (missing and unreadable folders keep a dimmed
// tile and recover), its hover label, what its tile draws (Folder or
// the pile of the first items), thumbnails used only when valid, and the
// pile's geometry staying inside the tile.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {
    baseName, type FolderState, type FolderStatus, initialState, isDimmed, nextState, stackLabel, STATUS_TEXT,
    thumbnailOf, tileContent,
} from '../src/dock/stacks/folder-state.js';
import {pileLayers, tiltedBounds} from '../src/dock/stacks/pile.js';
import {
    STACK_PILE_ITEM_SCALE, STACK_PILE_ITEMS, STACK_PILE_LAYER_SHIFT, STACK_PILE_ROTATIONS,
} from '../src/dock/tuning.js';

const STATUSES: FolderStatus[] = ['loading', 'ready', 'not-found', 'not-folder', 'unreadable'];

describe('folder stack state: reads, failures and the folder itself', () => {
    test('a new stack is loading, with nothing to show', () => {
        assert.deepEqual(initialState(), {status: 'loading', items: []});
    });

    test('a read makes it ready with the items, from any state', () => {
        for (const status of STATUSES) {
            const s: FolderState<string> = {status, items: status === 'ready' ? ['old'] : []};
            assert.deepEqual(nextState(s, {kind: 'read', items: ['a', 'b']}), {status: 'ready', items: ['a', 'b']});
        }
    });

    test('a failed read shows why and drops the items; the tile is then dimmed', () => {
        for (const error of ['not-found', 'not-folder', 'unreadable'] as const) {
            const s = nextState<string>({status: 'ready', items: ['a']}, {kind: 'failed', error});
            assert.deepEqual(s, {status: error, items: []});
            assert.equal(isDimmed(s.status), true);
        }
    });

    test('a cancelled read changes nothing', () => {
        for (const status of STATUSES) {
            const s: FolderState<string> = {status, items: ['x']};
            assert.equal(nextState(s, {kind: 'failed', error: 'cancelled'}), s);
        }
    });

    test('the folder itself gone: not found at once; it comes back on the next read', () => {
        let s = nextState<string>({status: 'ready', items: ['a']}, {kind: 'gone'});
        assert.deepEqual(s, {status: 'not-found', items: []});
        s = nextState(s, {kind: 'failed', error: 'not-found'});
        assert.equal(s.status, 'not-found');
        s = nextState(s, {kind: 'read', items: []});
        assert.deepEqual(s, {status: 'ready', items: []});
        assert.equal(isDimmed(s.status), false);
    });

    test('only the failure states are dimmed', () => {
        assert.deepEqual(STATUSES.filter(isDimmed), ['not-found', 'not-folder', 'unreadable']);
    });
});

describe('folder stack state: the hover label', () => {
    test('the folder\'s name while loading or ready; with the reason otherwise', () => {
        assert.equal(stackLabel('Downloads', 'loading'), 'Downloads');
        assert.equal(stackLabel('Downloads', 'ready'), 'Downloads');
        assert.equal(stackLabel('Downloads', 'not-found'), 'Downloads — folder not found');
        assert.equal(stackLabel('Work', 'not-folder'), 'Work — not a folder');
        assert.equal(stackLabel('Work', 'unreadable'), 'Work — folder can’t be read');
        assert.equal(Object.keys(STATUS_TEXT).length, 3);
    });

    test('a folder\'s base name', () => {
        assert.equal(baseName('/home/u/Downloads'), 'Downloads');
        assert.equal(baseName('/home/u/Downloads/'), 'Downloads');
        assert.equal(baseName('/srv'), 'srv');
        assert.equal(baseName('/'), '/');
    });
});

describe('folder stack state: what the tile draws', () => {
    const ready = (items: string[]): FolderState<string> => ({status: 'ready', items});

    test('Display as Folder always draws the folder', () => {
        for (const status of STATUSES) {
            assert.deepEqual(tileContent('folder', {status, items: status === 'ready' ? ['a'] : []}), {kind: 'folder'});
        }
    });

    test('Display as Stack piles the first items in the stack\'s order', () => {
        assert.equal(STACK_PILE_ITEMS, 3);
        assert.deepEqual(tileContent('stack', ready(['a', 'b', 'c', 'd', 'e'])), {kind: 'pile', items: ['a', 'b', 'c']});
        assert.deepEqual(tileContent('stack', ready(['a', 'b'])), {kind: 'pile', items: ['a', 'b']});
        assert.deepEqual(tileContent('stack', ready(['a'])), {kind: 'pile', items: ['a']});
        assert.deepEqual(tileContent('stack', ready(['a', 'b', 'c']), 1), {kind: 'pile', items: ['a']});
    });

    test('Display as Stack with nothing to pile draws the folder (empty, loading, missing, unreadable)', () => {
        assert.deepEqual(tileContent('stack', ready([])), {kind: 'folder'});
        for (const status of ['loading', 'not-found', 'not-folder', 'unreadable'] as const) {
            assert.deepEqual(tileContent('stack', {status, items: []}), {kind: 'folder'}, status);
        }
        assert.deepEqual(tileContent('stack', ready(['a']), 0), {kind: 'folder'});
        // Only a ready folder piles, even if a state carried items (nextState never makes one).
        for (const status of ['loading', 'not-found', 'not-folder', 'unreadable'] as const) {
            assert.deepEqual(tileContent('stack', {status, items: ['stale']}), {kind: 'folder'}, `${status} with items`);
        }
    });
});

describe('folder stack state: thumbnails', () => {
    test('used only when the path is set and valid and the thumbnail did not fail', () => {
        assert.equal(thumbnailOf('/t/a.png', true, false), '/t/a.png');
        assert.equal(thumbnailOf('/t/a.png', true, null), '/t/a.png');
        assert.equal(thumbnailOf('/t/a.png', false, false), null, 'stale');
        assert.equal(thumbnailOf('/t/a.png', null, null), null, 'validity unknown');
        assert.equal(thumbnailOf(null, true, true), null, 'failed');
        assert.equal(thumbnailOf('/t/a.png', true, true), null, 'failed wins');
        assert.equal(thumbnailOf('', true, false), null);
        assert.equal(thumbnailOf(null, null, null), null, 'none');
    });
});

describe('stack pile geometry', () => {
    test('nothing for no items or no box', () => {
        assert.deepEqual(pileLayers(0, 128), []);
        assert.deepEqual(pileLayers(-1, 128), []);
        assert.deepEqual(pileLayers(3, 0), []);
        assert.deepEqual(pileLayers(3, NaN), []);
    });

    test('back to front: the first item last, on top, straight, against the bottom, centred', () => {
        for (const box of [128, 256]) {
            const layers = pileLayers(3, box);
            assert.deepEqual(layers.map(l => l.item), [2, 1, 0]);
            const top = layers.at(-1)!;
            assert.equal(top.rotation, 0);
            assert.equal(top.size, Math.round(box * STACK_PILE_ITEM_SCALE));
            assert.equal(top.y + top.size, box);
            assert.ok(Math.abs(top.x * 2 + top.size - box) <= 1, `centred within a pixel at ${box}`);
        }
    });

    test('each layer behind sits higher by the shift and is tilted, alternating', () => {
        const box = 128;
        const layers = pileLayers(3, box);
        const byItem = [...layers].sort((a, b) => a.item - b.item);
        for (let i = 1; i < 3; i++) {
            assert.equal(byItem[i - 1].y - byItem[i].y, Math.round(box - byItem[0].size - (i - 1) * STACK_PILE_LAYER_SHIFT * box) -
                Math.round(box - byItem[0].size - i * STACK_PILE_LAYER_SHIFT * box));
            assert.ok(byItem[i].y < byItem[i - 1].y);
            assert.notEqual(byItem[i].rotation, 0);
            assert.equal(byItem[i].rotation, STACK_PILE_ROTATIONS[i]);
        }
        assert.ok(Math.sign(byItem[1].rotation) !== Math.sign(byItem[2].rotation));
        for (const r of STACK_PILE_ROTATIONS) assert.ok(Math.abs(r) <= 10, 'a few degrees');
    });

    test('fewer items: fewer layers, the same places', () => {
        const three = pileLayers(3, 128);
        const one = pileLayers(1, 128);
        assert.deepEqual(one, [three.at(-1)]);
        assert.deepEqual(pileLayers(2, 128), three.slice(1));
    });

    test('every layer, tilted, stays inside the tile square', () => {
        for (const box of [48, 64, 96, 128, 192, 256]) {
            for (const layer of pileLayers(STACK_PILE_ITEMS, box)) {
                const b = tiltedBounds(layer);
                assert.ok(b.x0 >= 0 && b.y0 >= 0 && b.x1 <= box && b.y1 <= box, `box ${box} item ${layer.item}: ${JSON.stringify(b)}`);
            }
        }
    });
});
