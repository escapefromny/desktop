// The host's own copy of the program's dock geometry (dock-process/reach.ts:
// where it reserves the strip, where the overview lets go of its grab, where
// a pinned app lands, and where the headless probe points) is the in-shell
// dock's tuning, which the golden files tie to the program's Rust constants
// (crates/dock/golden/constants.txt, dock-process-golden.test.ts). Without
// this, reach.ts could drift from both docks with every golden test green.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

import {EDGE_MARGIN, GAP, ICON, PADDING, RESERVED, SEPARATOR, SLOT} from '../src/dock/reach.js';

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
