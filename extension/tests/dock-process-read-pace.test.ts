// How often the host reads the program's stdout (R1H-01, R1H-02): reads
// start at least READ_GAP_MS apart, a read after a quiet spell at once, and
// the pace still lets a byte flood reach the session's byte budget.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {READ_BYTES, READ_GAP_MS, readDelay} from '../src/program/read-pace.js';
import {MAX_BYTES_PER_SECOND} from '../src/dock/session-parts.js';

describe('dock host: the read pace', () => {
    test('the first read, and one after a quiet spell, start at once', () => {
        assert.equal(readDelay(-Infinity, 0), 0);
        assert.equal(readDelay(1000, 1000 + READ_GAP_MS), 0, 'exactly the gap');
        assert.equal(readDelay(1000, 60_000), 0);
    });

    test('a read sooner waits out the rest of the gap, never more', () => {
        assert.equal(readDelay(1000, 1000), READ_GAP_MS);
        assert.equal(readDelay(1000, 1001), READ_GAP_MS - 1);
        assert.equal(readDelay(1000, 1000 + READ_GAP_MS - 0.5), 0.5);
        for (let since = 0; since < READ_GAP_MS; since += 0.25) {
            assert.equal(since + readDelay(1000, 1000 + since), READ_GAP_MS);
        }
    });

    test('a clock that went back does not hold reads up', () => {
        assert.equal(readDelay(1000, 999), 0);
    });

    test('at most 250 reads a second, and they still carry more than the byte budget', () => {
        assert.equal(READ_GAP_MS, 4);
        assert.equal(READ_BYTES, 64 * 1024);
        assert.equal(1000 / READ_GAP_MS, 250);
        assert.ok((1000 / READ_GAP_MS) * READ_BYTES > MAX_BYTES_PER_SECOND, 'a byte flood is seen as one');
    });
});
