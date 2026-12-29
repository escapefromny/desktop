import assert from 'node:assert/strict';
import {test} from 'node:test';

import {Once} from '../src/hauk/once.js';

test('hauk is loaded once, and only for the menu bar', () => {
    let loads = 0;
    const once = new Once(() => loads++);
    once.follow(false);
    assert.equal(loads, 0);
    for (const wanted of [true, true, false, true]) once.follow(wanted);
    assert.equal(loads, 1);
});

test('one that cannot be loaded is not tried again', () => {
    let tries = 0;
    const once = new Once(() => {
        tries++;
        throw new Error('no');
    });
    assert.throws(() => once.follow(true));
    once.follow(true);
    assert.equal(tries, 1);
});
