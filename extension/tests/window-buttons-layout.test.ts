import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {layoutOnApply, layoutOnRemove, OUR_LAYOUT} from '../src/window-buttons/layout.js';

const USERS = 'appmenu:minimize,maximize,close';

describe('button-layout', () => {
    test('ours is close, minimize, zoom on the left', () => {
        assert.equal(OUR_LAYOUT, 'close,minimize,maximize:');
    });

    test('first apply saves the user\'s value and sets ours', () => {
        assert.deepEqual(layoutOnApply(null, USERS), {record: {saved: USERS, set: OUR_LAYOUT}, write: OUR_LAYOUT});
    });

    test('first apply when the user already has our value records it and writes nothing', () => {
        assert.deepEqual(layoutOnApply(null, OUR_LAYOUT), {record: {saved: OUR_LAYOUT, set: OUR_LAYOUT}, write: null});
    });

    test('a reconcile with a record changes nothing, even if the user changed the value', () => {
        const record = {saved: USERS, set: OUR_LAYOUT};
        assert.deepEqual(layoutOnApply(record, OUR_LAYOUT), {record, write: null});
        assert.deepEqual(layoutOnApply(record, ':close'), {record, write: null});
    });

    test('a pending record is checked again: still the saved value means our write never happened', () => {
        const pending = {saved: USERS, set: OUR_LAYOUT, pending: true as const};
        const confirmed = {saved: USERS, set: OUR_LAYOUT};
        assert.deepEqual(layoutOnApply(pending, USERS), {record: confirmed, write: OUR_LAYOUT});
        assert.deepEqual(layoutOnApply(pending, OUR_LAYOUT), {record: confirmed, write: null});
        assert.deepEqual(layoutOnApply(pending, ':close'), {record: confirmed, write: null});
        const same = {saved: OUR_LAYOUT, set: OUR_LAYOUT, pending: true as const};
        assert.deepEqual(layoutOnApply(same, OUR_LAYOUT), {record: {saved: OUR_LAYOUT, set: OUR_LAYOUT}, write: null});
    });

    test('remove with a pending record restores only while ours is set, as with any record', () => {
        const pending = {saved: USERS, set: OUR_LAYOUT, pending: true as const};
        assert.equal(layoutOnRemove(pending, OUR_LAYOUT), USERS);
        assert.equal(layoutOnRemove(pending, USERS), null);
    });

    test('remove restores the saved value while ours is still set', () => {
        assert.equal(layoutOnRemove({saved: USERS, set: OUR_LAYOUT}, OUR_LAYOUT), USERS);
    });

    test('remove leaves a value the user changed while we were on', () => {
        assert.equal(layoutOnRemove({saved: USERS, set: OUR_LAYOUT}, ':close'), null);
        assert.equal(layoutOnRemove({saved: USERS, set: OUR_LAYOUT}, USERS), null);
    });

    test('remove with a saved value equal to ours writes nothing', () => {
        assert.equal(layoutOnRemove({saved: OUR_LAYOUT, set: OUR_LAYOUT}, OUR_LAYOUT), null);
    });

    test('remove without a record writes nothing', () => {
        assert.equal(layoutOnRemove(null, OUR_LAYOUT), null);
    });

    test('an empty saved value is restored too', () => {
        assert.equal(layoutOnRemove({saved: '', set: OUR_LAYOUT}, OUR_LAYOUT), '');
    });
});
