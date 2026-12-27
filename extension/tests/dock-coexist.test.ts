import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {
    cleanRecord, isNoop, isUserSession, OTHER_DOCKS, type OtherDock, reconcile, STATE_DEACTIVATING, stopKind,
    userTurnedOn,
} from '../src/dock/coexist-model.js';

const UBUNTU = 'ubuntu-dock@ubuntu.com';
const D2D = 'dash-to-dock@micxgx.gmail.com';

function dock(uuid: string, flags: Partial<OtherDock> = {}): OtherDock {
    return {uuid, installed: true, enabled: false, canChange: true, ...flags};
}

describe('dock coexistence: the docks replaced', () => {
    test('are Ubuntu Dock and Dash to Dock', () => {
        assert.deepEqual([...OTHER_DOCKS], [UBUNTU, D2D]);
    });

    test('DEACTIVATING is 7, as in GNOME Shell 50.1', () => {
        assert.equal(STATE_DEACTIVATING, 7);
    });
});

describe('dock coexistence: one dock, every state', () => {
    // [oursOn, installed, enabled, canChange, recorded] -> [disable, enable, recorded after]
    type Row = [boolean, boolean, boolean, boolean, boolean, boolean, boolean, boolean];
    const rows: Row[] = [
        // ours on
        [true, true, true, true, false, /* -> */ true, false, true], // enabled: turn off, record
        [true, true, true, true, true, /* -> */ true, false, true], // recorded yet enabled: off again, kept
        [true, true, true, false, false, /* -> */ false, false, false], // locked down: left alone
        [true, true, true, false, true, /* -> */ false, false, false], // locked down and on: nothing to restore
        [true, true, false, true, false, /* -> */ false, false, false], // off by the user: not ours to record
        [true, true, false, true, true, /* -> */ false, false, true], // off by us: stays off, recorded
        [true, true, false, false, false, /* -> */ false, false, false],
        [true, true, false, false, true, /* -> */ false, false, true],
        [true, false, false, true, false, /* -> */ false, false, false], // not installed: untouched
        [true, false, false, true, true, /* -> */ false, false, false], // not installed: dropped
        // ours off
        [false, true, true, true, false, /* -> */ false, false, false], // the user's dock: untouched
        [false, true, true, true, true, /* -> */ false, false, false], // already back on: dropped
        [false, true, true, false, true, /* -> */ false, false, false],
        [false, true, false, true, false, /* -> */ false, false, false], // off by the user: untouched
        [false, true, false, true, true, /* -> */ false, true, false], // off by us: back on, dropped
        [false, true, false, false, true, /* -> */ false, false, true], // locked down: kept for later
        [false, true, false, false, false, /* -> */ false, false, false],
        [false, false, false, true, true, /* -> */ false, false, false], // uninstalled: dropped
        [false, false, false, true, false, /* -> */ false, false, false],
    ];
    for (const [oursOn, installed, enabled, canChange, recorded, dis, en, rec] of rows) {
        const name = `ours ${oursOn ? 'on' : 'off'}, ${installed ? '' : 'not '}installed, ` +
            `${enabled ? 'enabled' : 'disabled'}, ${canChange ? 'changeable' : 'locked'}, ` +
            `${recorded ? 'recorded' : 'unrecorded'}`;
        test(name, () => {
            for (const uuid of OTHER_DOCKS) {
                const plan = reconcile(oursOn, [dock(uuid, {installed, enabled, canChange})],
                    recorded ? [uuid] : []);
                assert.deepEqual(plan, {
                    disable: dis ? [uuid] : [],
                    enable: en ? [uuid] : [],
                    record: rec ? [uuid] : [],
                });
            }
        });
    }

    test('a dock missing from the states counts as not installed', () => {
        assert.deepEqual(reconcile(true, [], [UBUNTU]), {disable: [], enable: [], record: []});
        assert.deepEqual(reconcile(false, [], [UBUNTU]), {disable: [], enable: [], record: []});
    });
});

describe('dock coexistence: both docks', () => {
    test('ours on with both enabled turns both off and records both in order', () => {
        const plan = reconcile(true, [dock(D2D, {enabled: true}), dock(UBUNTU, {enabled: true})], []);
        assert.deepEqual(plan, {disable: [UBUNTU, D2D], enable: [], record: [UBUNTU, D2D]});
    });

    test('a new turn-off is recorded after what is already recorded', () => {
        const plan = reconcile(true, [dock(UBUNTU), dock(D2D, {enabled: true})], [UBUNTU]);
        assert.deepEqual(plan, {disable: [D2D], enable: [], record: [UBUNTU, D2D]});
        const again = reconcile(true, [dock(UBUNTU, {enabled: true}), dock(D2D)], [D2D]);
        assert.deepEqual(again, {disable: [UBUNTU], enable: [], record: [D2D, UBUNTU]});
    });

    test('ours off restores both recorded docks in recorded order', () => {
        const plan = reconcile(false, [dock(UBUNTU), dock(D2D)], [D2D, UBUNTU]);
        assert.deepEqual(plan, {disable: [], enable: [D2D, UBUNTU], record: []});
    });

    test('ours off restores only what is recorded', () => {
        const plan = reconcile(false, [dock(UBUNTU), dock(D2D)], [UBUNTU]);
        assert.deepEqual(plan, {disable: [], enable: [UBUNTU], record: []});
    });

    test('Dash to Dock installed without Ubuntu Dock', () => {
        const plan = reconcile(true, [dock(UBUNTU, {installed: false}), dock(D2D, {enabled: true})], []);
        assert.deepEqual(plan, {disable: [D2D], enable: [], record: [D2D]});
    });

    test('neither installed: nothing to do, and the record empties', () => {
        const none = [dock(UBUNTU, {installed: false}), dock(D2D, {installed: false})];
        for (const on of [true, false]) {
            assert.deepEqual(reconcile(on, none, []), {disable: [], enable: [], record: []});
            assert.deepEqual(reconcile(on, none, [UBUNTU, D2D]), {disable: [], enable: [], record: []});
        }
    });
});

describe('dock coexistence: idempotence', () => {
    // Apply a plan to the states the way the extension manager would.
    function after(docks: OtherDock[], plan: {disable: string[], enable: string[]}): OtherDock[] {
        return docks.map(d => ({
            ...d,
            enabled: plan.enable.includes(d.uuid) ? true : plan.disable.includes(d.uuid) ? false : d.enabled,
        }));
    }
    const flags = [false, true];
    test('a second reconcile after applying the first changes nothing, for every state', () => {
        let cases = 0;
        for (const on of flags) for (const ui of flags) for (const ue of flags) for (const uc of flags)
            for (const ur of flags) for (const di of flags) for (const de of flags) for (const dr of flags) {
                const docks = [dock(UBUNTU, {installed: ui, enabled: ue, canChange: uc}),
                    dock(D2D, {installed: di, enabled: de})];
                const record = [...(ur ? [UBUNTU] : []), ...(dr ? [D2D] : [])];
                const first = reconcile(on, docks, record);
                const second = reconcile(on, after(docks, first), first.record);
                assert.ok(isNoop(second, first.record), JSON.stringify({on, docks, record, first, second}));
                // Never both turns a dock off and on, never touches an uninstalled one.
                for (const uuid of first.disable) assert.ok(!first.enable.includes(uuid));
                for (const uuid of [...first.disable, ...first.enable]) {
                    assert.ok(docks.find(d => d.uuid === uuid)?.installed);
                }
                // Ours on never enables; ours off never disables.
                if (on) assert.deepEqual(first.enable, []);
                else assert.deepEqual(first.disable, []);
                cases++;
            }
        assert.equal(cases, 256);
    });

    test('isNoop needs no calls and the same record', () => {
        assert.ok(isNoop({disable: [], enable: [], record: [UBUNTU]}, [UBUNTU]));
        assert.ok(!isNoop({disable: [], enable: [], record: [UBUNTU]}, []));
        assert.ok(!isNoop({disable: [UBUNTU], enable: [], record: [UBUNTU]}, [UBUNTU]));
        assert.ok(!isNoop({disable: [], enable: [UBUNTU], record: []}, []));
        assert.ok(!isNoop({disable: [], enable: [], record: [UBUNTU, D2D]}, [D2D, UBUNTU]));
    });
});

describe('dock coexistence: the record', () => {
    test('drops duplicates and UUIDs of other extensions', () => {
        assert.deepEqual(cleanRecord([UBUNTU, 'x@y', UBUNTU, '', D2D, D2D]), [UBUNTU, D2D]);
        assert.deepEqual(cleanRecord([]), []);
    });

    test('a junk record is cleaned by the next reconcile', () => {
        const plan = reconcile(true, [dock(UBUNTU)], ['snake@escapefromny', UBUNTU, UBUNTU]);
        assert.deepEqual(plan.record, [UBUNTU]);
        assert.deepEqual(reconcile(false, [dock(UBUNTU)], ['tiling-assistant@ubuntu.com']).enable, []);
    });
});

describe('dock coexistence: why the extension stops', () => {
    test('user session modes', () => {
        assert.ok(isUserSession('user', null));
        assert.ok(isUserSession('ubuntu', 'user'));
        assert.ok(!isUserSession('unlock-dialog', null));
        assert.ok(!isUserSession('unlock-dialog', undefined));
        assert.ok(!isUserSession('gdm', null));
        assert.ok(!isUserSession('initial-setup', null));
        assert.ok(!isUserSession(undefined, undefined));
    });

    test('lock screen keeps the record whatever our state', () => {
        for (const state of [STATE_DEACTIVATING, 1, undefined]) assert.equal(stopKind(state, false), 'session');
    });

    test('a real disable in a user session restores', () => {
        assert.equal(stopKind(STATE_DEACTIVATING, true), 'user');
    });

    test('a disable while still ACTIVE is the shell re-ordering extensions', () => {
        assert.equal(stopKind(1, true), 'reorder');
        assert.equal(stopKind(undefined, true), 'reorder');
        assert.equal(stopKind('7', true), 'reorder');
    });
});

describe('dock coexistence: the user turning another dock on', () => {
    test('counts only a seen off -> on change while ours is on', () => {
        assert.ok(userTurnedOn(true, false, true));
        assert.ok(!userTurnedOn(false, false, true));
        assert.ok(!userTurnedOn(true, true, true));
        assert.ok(!userTurnedOn(true, true, false));
        assert.ok(!userTurnedOn(true, false, false));
        assert.ok(!userTurnedOn(true, undefined, true));
    });
});
