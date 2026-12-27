// A record saved before its change is pending until the change is
// confirmed: a later apply checks it again instead of trusting it, and
// remove deletes nothing it cannot confirm it made.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {apply} from '../src/window-buttons/apply.js';
import {addEntries, confirmPending, removeEntries, type FlatpakRecord} from '../src/window-buttons/flatpak.js';
import {NO_FACTS} from '../src/window-buttons/flatpak-record.js';
import {OUR_LAYOUT} from '../src/window-buttons/layout.js';
import {remove} from '../src/window-buttons/remove.js';
import {parseState, type State} from '../src/window-buttons/state.js';
import {DATA, DEFAULT_LAYOUT, EXT, FakeIo, OVERRIDES, STATE_PATH, StateWritesFailAfter} from './window-buttons-fakes.js';

const G3 = 'xdg-config/gtk-3.0:ro';
const G4 = 'xdg-config/gtk-4.0:ro';
const OURS_FILE = `[Context]\nfilesystems=${G3};${G4};\n`;

function stateOf(io: FakeIo): State {
    const loaded = parseState(io.text(STATE_PATH));
    assert.equal(loaded.status, 'ok');
    return loaded.state;
}

describe('a pending layout record', () => {
    /** What apply creates and the layout record saved, then setLayout and every later state write fail. */
    function failedLayout(): StateWritesFailAfter {
        const io = new StateWritesFailAfter(2);
        io.flatpak = false;
        io.failures.add('setLayout');
        assert.equal(apply(io, EXT).errors.length, 2);
        assert.deepEqual(stateOf(io).layout, {saved: DEFAULT_LAYOUT, set: OUR_LAYOUT, pending: true});
        assert.equal(io.layout, DEFAULT_LAYOUT);
        io.heal();
        return io;
    }

    test('still the user\'s value: a healthy reconcile sets ours and confirms it', () => {
        const io = failedLayout();
        assert.deepEqual(apply(io, EXT), {errors: []});
        assert.equal(io.layout, OUR_LAYOUT);
        assert.deepEqual(stateOf(io).layout, {saved: DEFAULT_LAYOUT, set: OUR_LAYOUT});
        io.layoutWrites = [];
        apply(io, EXT);
        apply(io, EXT);
        assert.deepEqual(io.layoutWrites, []);
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.layout, DEFAULT_LAYOUT);
    });

    test('already ours (the write happened): confirmed without writing', () => {
        const io = failedLayout();
        io.layout = OUR_LAYOUT;
        apply(io, EXT);
        assert.deepEqual(io.layoutWrites, []);
        assert.deepEqual(stateOf(io).layout, {saved: DEFAULT_LAYOUT, set: OUR_LAYOUT});
        remove(io);
        assert.equal(io.layout, DEFAULT_LAYOUT);
    });

    test('changed by the user meanwhile: left alone and confirmed', () => {
        const io = failedLayout();
        io.layout = ':close';
        apply(io, EXT);
        assert.deepEqual(io.layoutWrites, []);
        assert.equal(io.layout, ':close');
        assert.deepEqual(stateOf(io).layout, {saved: DEFAULT_LAYOUT, set: OUR_LAYOUT});
        remove(io);
        assert.equal(io.layout, ':close');
    });

    test('a reconcile whose write fails again keeps it pending', () => {
        const io = failedLayout();
        io.failures.add('setLayout');
        assert.equal(apply(io, EXT).errors.length, 1);
        assert.equal(stateOf(io).layout!.pending, true);
    });

    test('remove restores the saved value only while ours is set', () => {
        const io = failedLayout();
        assert.deepEqual(remove(io), {errors: []});
        assert.deepEqual(io.layoutWrites, []);
        assert.equal(io.has(STATE_PATH), false);
    });
});

describe('a pending Flatpak record', () => {
    /** What apply creates and the Flatpak record saved, then the overrides write and every later state write fail. */
    function failedOverrides(): StateWritesFailAfter {
        const io = new StateWritesFailAfter(2);
        io.failures.add(`write ${OVERRIDES}`);
        apply(io, EXT);
        const flatpak = stateOf(io).flatpak!;
        assert.deepEqual([flatpak.pending?.added, flatpak.pending?.createdFile, flatpak.added, flatpak.createdFile],
            [[G3, G4], true, [], false]);
        assert.equal(io.has(OVERRIDES), false);
        io.heal();
        return io;
    }

    test('nothing written: a healthy reconcile adds ours and confirms it; remove deletes the file it made', () => {
        const io = failedOverrides();
        assert.deepEqual(apply(io, EXT), {errors: []});
        assert.equal(io.text(OVERRIDES), OURS_FILE);
        const flatpak = stateOf(io).flatpak!;
        assert.equal(flatpak.pending, undefined);
        assert.deepEqual([flatpak.added, flatpak.createdFile], [[G3, G4], true]);
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.has(OVERRIDES), false);
        assert.equal(io.has(`${DATA}/flatpak`), false);
    });

    test('a file the user made meanwhile with the same grants survives remove', () => {
        const io = failedOverrides();
        io.putFile(OVERRIDES, OURS_FILE);
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.text(OVERRIDES), '[Context]\nfilesystems=\n');
        assert.equal(io.has(STATE_PATH), false);
    });

    test('a file the user made meanwhile, then a reconcile: claimed entries only, never the file', () => {
        const io = failedOverrides();
        io.putFile(OVERRIDES, OURS_FILE);
        io.ops = [];
        assert.deepEqual(apply(io, EXT), {errors: []});
        assert.ok(!io.ops.includes(`write ${OVERRIDES}`));
        const flatpak = stateOf(io).flatpak!;
        assert.deepEqual([flatpak.added, flatpak.createdFile, flatpak.createdGroup, flatpak.createdKey, flatpak.pending],
            [[G3, G4], false, false, false, undefined]);
        remove(io);
        assert.equal(io.text(OVERRIDES), '[Context]\nfilesystems=\n');
    });

    test('the write happened but was never confirmed: a reconcile keeps it without writing again', () => {
        const io = new StateWritesFailAfter(2);
        apply(io, EXT);
        assert.equal(io.text(OVERRIDES), OURS_FILE);
        assert.deepEqual(stateOf(io).flatpak!.pending?.added, [G3, G4]);
        io.heal();
        io.ops = [];
        assert.deepEqual(apply(io, EXT), {errors: []});
        assert.ok(!io.ops.includes(`write ${OVERRIDES}`));
        assert.deepEqual(stateOf(io).flatpak!.added, [G3, G4]);
        remove(io);
        assert.equal(io.text(OVERRIDES), '[Context]\nfilesystems=\n');
    });

    test('a re-add checks again for a denial the user added meanwhile', () => {
        const io = failedOverrides();
        io.putFile(OVERRIDES, '[Context]\nfilesystems=!xdg-config/gtk-4.0;\n');
        apply(io, EXT);
        assert.equal(io.text(OVERRIDES), `[Context]\nfilesystems=!xdg-config/gtk-4.0;${G3};\n`);
        assert.deepEqual(stateOf(io).flatpak!.added, [G3]);
        assert.ok(io.logs.some(l => l.includes('flatpak overrides deny gtk-4.0')));
    });

    test('remove with no file: the record is cleared and the empty dirs it made go', () => {
        const io = failedOverrides();
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.has(`${DATA}/flatpak`), false);
        assert.equal(io.has(STATE_PATH), false);
    });
});

describe('confirmPending and removeEntries with a pending record', () => {
    // Nothing confirmed yet; all of it pending.
    const facts = {added: [G3, G4], createdFile: true, createdGroup: true, createdKey: true, createdDirs: ['/d']};
    const pending: FlatpakRecord = {...NO_FACTS, pending: facts};
    const listed = (...list: string[]) => ({hasGroup: true, list});

    test('only the entries in the list stay ours; nothing created is claimed', () => {
        assert.deepEqual(confirmPending(['a', G4], pending), {
            added: [G4], createdFile: false, createdGroup: false, createdKey: false, createdDirs: ['/d'],
        });
    });

    test('an entry is ours only exactly as we wrote it', () => {
        assert.deepEqual(confirmPending([` ${G4} `], pending)!.added, []);
    });

    test('none there: only the dirs', () => {
        assert.deepEqual(confirmPending(null, pending), {
            added: [], createdFile: false, createdGroup: false, createdKey: false, createdDirs: ['/d'],
        });
        assert.equal(confirmPending(['a'], {...NO_FACTS, pending: {...facts, createdDirs: []}}), null);
    });

    test('a confirmed record lets addEntries add back what is missing', () => {
        const confirmed = confirmPending(['a'], {...NO_FACTS, pending: {...facts, createdDirs: []}});
        assert.equal(confirmed, null);
        assert.deepEqual(addEntries(listed('a'), ['gtk-3.0', 'gtk-4.0'], confirmed).list, ['a', G3, G4]);
    });

    test('remove keeps the key, group and file of a pending record', () => {
        assert.deepEqual(removeEntries(listed(G3, G4), pending), {edit: {list: [], dropEmptyGroup: false}, deleteIfEmpty: false});
        assert.deepEqual(removeEntries(listed(G3, G4), facts), {edit: {list: null, dropEmptyGroup: true}, deleteIfEmpty: true});
    });
});
