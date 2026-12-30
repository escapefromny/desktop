// The host's own copy of the program's dock geometry (dock-process/reach.ts:
// where it reserves the strip, where the overview lets go of its grab, where
// a pinned app lands, and where the headless probe points) is the in-shell
// dock's tuning, which the golden files tie to the program's Rust constants
// (crates/dock/golden/constants.txt, dock-process-golden.test.ts). Without
// this, reach.ts could drift from both docks with every golden test green.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

import {
    dockWidth, EDGE_MARGIN, GAP, ICON, iconRect, PADDING, reachOf, RESERVED, SEPARATOR, SLOT,
} from '../src/dock/reach.js';

describe('the host\'s dock geometry', () => {
    test('slot and reserved band match the icon, gap, padding and edge margin', () => {
        assert.equal(SLOT, ICON + GAP);
        assert.equal(RESERVED, 2 * PADDING + ICON + EDGE_MARGIN);
    });

    test('matches the golden file the program\'s tests read', () => {
        const golden = new Map(readFileSync('../crates/dock/golden/constants.txt', 'utf8').trim().split('\n')
            .map(line => line.split(' ') as [string, string]));
        assert.deepEqual([ICON, GAP, PADDING, EDGE_MARGIN, SEPARATOR],
            ['ICON_SIZE_DEFAULT', 'ICON_GAP', 'DOCK_PADDING', 'DOCK_EDGE_MARGIN', 'SEPARATOR_EXTENT'].map(n => Number(golden.get(n))));
    });
});

describe('where a tile\'s icon is', () => {
    const tiles = [
        {kind: 'app', key: 'app:a'}, {kind: 'app', key: 'app:b'}, {kind: 'separator', key: 'separator:trash'}, {kind: 'app', key: 'trash'},
    ] as const;
    // A second monitor's corner, so an answer from the wrong origin shows.
    const frame = {x: 1000, y: 500, width: 1200, height: 300};
    const at = (key: string, iconSize = ICON) => iconRect(reachOf(frame, tiles, false, 0, iconSize), tiles, key, iconSize);

    test('icons stand on the dock\'s padding, a slot apart, a separator between', () => {
        const left = 1000 + (1200 - dockWidth(tiles)) / 2 + PADDING + GAP / 2;
        const y = 800 - EDGE_MARGIN - PADDING - ICON;
        assert.deepEqual(at('app:a'), {x: left, y, width: ICON, height: ICON});
        assert.deepEqual(at('app:b'), {x: left + SLOT, y, width: ICON, height: ICON});
        assert.deepEqual(at('trash'), {x: left + 2 * SLOT + SEPARATOR, y, width: ICON, height: ICON});
    });

    test('the row is centred in the frame at any size', () => {
        for (const size of [16, 48, 77, 128]) {
            const first = at('app:a', size);
            const last = at('trash', size);
            assert.ok(first && last);
            assert.ok(Math.abs((first.x - 1000) - (2200 - (last.x + size))) <= 1, `at ${size}`);
            assert.equal(first.y + size, 800 - EDGE_MARGIN - PADDING);
        }
    });

    test('whole px where centring gives a half', () => {
        const odd = iconRect(reachOf({...frame, width: 1201}, tiles, false, 0), tiles, 'app:a');
        assert.ok(odd && Number.isInteger(odd.x));
    });

    test('none for an app with no tile, or with no dock window', () => {
        assert.equal(at('app:c'), null);
        assert.equal(iconRect(null, tiles, 'app:a'), null);
    });
});
