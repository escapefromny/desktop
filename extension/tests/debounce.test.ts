import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {Debouncer} from '../src/cabbie/debounce.js';
import {FakeTimer} from './fakes.js';

function setup() {
    const timer = new FakeTimer();
    const runs: number[] = [];
    const debouncer = new Debouncer(timer, 50, () => runs.push(timer.now));
    return {timer, runs, debouncer};
}

describe('Debouncer', () => {
    test('runs once after the quiet period', () => {
        const {timer, runs, debouncer} = setup();
        debouncer.trigger();
        assert.equal(debouncer.pending, true);
        timer.advance(49);
        assert.deepEqual(runs, []);
        timer.advance(1);
        assert.deepEqual(runs, [50]);
        assert.equal(debouncer.pending, false);
    });

    test('collapses a burst into one trailing run', () => {
        const {timer, runs, debouncer} = setup();
        for (let i = 0; i < 5; i++) {
            debouncer.trigger();
            timer.advance(30);
        }
        assert.deepEqual(runs, []);
        assert.equal(timer.pendingCount, 1);
        timer.advance(20);
        assert.deepEqual(runs, [170]);
    });

    test('runs again for a trigger after a completed run', () => {
        const {timer, runs, debouncer} = setup();
        debouncer.trigger();
        timer.advance(50);
        debouncer.trigger();
        timer.advance(50);
        assert.deepEqual(runs, [50, 100]);
    });

    test('cancel drops the pending run', () => {
        const {timer, runs, debouncer} = setup();
        debouncer.trigger();
        debouncer.cancel();
        assert.equal(debouncer.pending, false);
        assert.equal(timer.pendingCount, 0);
        timer.advance(1000);
        assert.deepEqual(runs, []);
    });

    test('cancel with nothing pending is a no-op', () => {
        const {timer, debouncer} = setup();
        debouncer.cancel();
        debouncer.trigger();
        timer.advance(50);
        debouncer.cancel();
        assert.equal(timer.pendingCount, 0);
    });
});
