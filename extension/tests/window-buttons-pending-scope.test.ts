// Only what one run adds to the Flatpak overrides is pending: what earlier
// runs confirmed (entries, the file, group and key we made, our dirs) stays
// confirmed through a failed or unconfirmed run, its re-check and remove.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {apply} from '../src/window-buttons/apply.js';
import {confirmPending, removeEntries, type FlatpakRecord} from '../src/window-buttons/flatpak.js';
import {allDirs, NO_FACTS} from '../src/window-buttons/flatpak-record.js';
import {remove} from '../src/window-buttons/remove.js';
import {parseState, type State} from '../src/window-buttons/state.js';
import {CONFIG, DATA, EXT, OVERRIDES, STATE_PATH, StateWritesFailAfter} from './window-buttons-fakes.js';

const G3 = 'xdg-config/gtk-3.0:ro';
const G4 = 'xdg-config/gtk-4.0:ro';
const DIRS = [`${DATA}/flatpak/overrides`, `${DATA}/flatpak`];
const CONFIRMED_G3: FlatpakRecord = {added: [G3], createdFile: true, createdGroup: true, createdKey: true, createdDirs: DIRS};
const PENDING_G4 = {...NO_FACTS, added: [G4]};

function stateOf(io: StateWritesFailAfter): State {
    const loaded = parseState(io.text(STATE_PATH));
    assert.equal(loaded.status, 'ok');
    return loaded.state;
}

/** A first apply without gtk-4.0: we create the overrides file with G3, and that is confirmed. */
function confirmedG3(): StateWritesFailAfter {
    const io = new StateWritesFailAfter();
    io.failures.add(`lstat ${CONFIG}/gtk-4.0`);
    assert.equal(apply(io, EXT).errors.length, 1);
    assert.equal(io.text(OVERRIDES), `[Context]\nfilesystems=${G3};\n`);
    assert.deepEqual(stateOf(io).flatpak, CONFIRMED_G3);
    io.failures.clear();
    return io;
}

/** gtk-4.0 is back; what it creates and the record of adding G4 are saved, then the overrides write and every later save fail. */
function writeFails(io: StateWritesFailAfter): void {
    io.failAfter(2);
    io.failures.add(`write ${OVERRIDES}`);
    apply(io, EXT);
    io.heal();
}

/** gtk-4.0 is back; what it creates and the record are saved and G4 written, then every later save fails. */
function savesFail(io: StateWritesFailAfter): void {
    io.failAfter(2);
    apply(io, EXT);
    io.heal();
}

const failures = [
    {name: 'the overrides write fails', run: writeFails, file: `[Context]\nfilesystems=${G3};\n`},
    {name: 'the write lands but is never confirmed', run: savesFail, file: `[Context]\nfilesystems=${G3};${G4};\n`},
];

for (const f of failures) {
    describe(`a confirmed G3, then adding G4 where ${f.name}`, () => {
        test('on disk, only G4 is pending; what was confirmed stays confirmed', () => {
            const io = confirmedG3();
            f.run(io);
            assert.equal(io.text(OVERRIDES), f.file);
            assert.deepEqual(stateOf(io).flatpak, {...CONFIRMED_G3, pending: PENDING_G4});
        });

        test('a healthy reconcile confirms G4 and keeps the file ours; remove deletes the file and our dirs', () => {
            const io = confirmedG3();
            f.run(io);
            assert.deepEqual(apply(io, EXT), {errors: []});
            assert.equal(io.text(OVERRIDES), `[Context]\nfilesystems=${G3};${G4};\n`);
            assert.deepEqual(stateOf(io).flatpak, {...CONFIRMED_G3, added: [G3, G4]});
            assert.deepEqual(remove(io), {errors: []});
            assert.equal(io.has(OVERRIDES), false);
            assert.equal(io.has(`${DATA}/flatpak`), false);
            assert.equal(io.has(STATE_PATH), false);
        });

        test('remove straight away also deletes the file and our dirs', () => {
            const io = confirmedG3();
            f.run(io);
            assert.deepEqual(remove(io), {errors: []});
            assert.equal(io.has(OVERRIDES), false);
            assert.equal(io.has(`${DATA}/flatpak`), false);
        });

        test('a confirmed entry the user took out is not added back', () => {
            const io = confirmedG3();
            f.run(io);
            // The user takes G3 out and adds an entry of their own.
            const users = f.file.replace(`${G3};`, 'home;');
            io.putFile(OVERRIDES, users);
            assert.deepEqual(apply(io, EXT), {errors: []});
            assert.equal(io.text(OVERRIDES), `[Context]\nfilesystems=home;${G4};\n`);
            assert.deepEqual(stateOf(io).flatpak, {...CONFIRMED_G3, added: [G3, G4]});
            apply(io, EXT);
            assert.ok(!io.text(OVERRIDES)!.includes(G3));
            // The file is the user's again once ours are out.
            assert.deepEqual(remove(io), {errors: []});
            assert.equal(io.text(OVERRIDES), '[Context]\nfilesystems=home;\n');
        });
    });
}

describe('the user took out a confirmed entry before a run that failed', () => {
    test('a healthy reconcile adds only the new entry', () => {
        const io = confirmedG3();
        io.putFile(OVERRIDES, '[Context]\nfilesystems=home;\n');
        writeFails(io);
        assert.deepEqual(stateOf(io).flatpak, {...CONFIRMED_G3, pending: PENDING_G4});
        assert.deepEqual(apply(io, EXT), {errors: []});
        assert.equal(io.text(OVERRIDES), `[Context]\nfilesystems=home;${G4};\n`);
    });
});

describe('confirmPending and removeEntries keep the confirmed part', () => {
    const record: FlatpakRecord = {...CONFIRMED_G3, pending: {...NO_FACTS, added: [G4], createdDirs: ['/p']}};
    const listed = (...list: string[]) => ({hasGroup: true, list});

    test('pending entry absent: the confirmed facts, as they were, plus the pending dirs', () => {
        assert.deepEqual(confirmPending([G3], record), {...CONFIRMED_G3, createdDirs: [...DIRS, '/p']});
    });

    test('pending entry present: claimed; created flags stay the confirmed ones', () => {
        assert.deepEqual(confirmPending(['x', G4], record), {...CONFIRMED_G3, added: [G3, G4], createdDirs: [...DIRS, '/p']});
    });

    test('a pending part never claims a key, group or file', () => {
        const made = {...record, pending: {...PENDING_G4, createdFile: true, createdGroup: true, createdKey: true}};
        const none = {...NO_FACTS, pending: made.pending};
        assert.deepEqual(confirmPending([G4], none), {...NO_FACTS, added: [G4]});
        assert.deepEqual(removeEntries(listed(G4), none), {edit: {list: [], dropEmptyGroup: false}, deleteIfEmpty: false});
    });

    test('a confirmed entry is kept even with the file gone; nothing left gives null', () => {
        assert.deepEqual(confirmPending(null, record)!.added, [G3]);
        assert.equal(confirmPending(null, {...NO_FACTS, pending: PENDING_G4}), null);
    });

    test('a pending entry the user also has once more counts once for each', () => {
        // G3 is confirmed; a pending G3 is a second occurrence, not there.
        assert.deepEqual(confirmPending([G3, G4], {...CONFIRMED_G3, pending: {...NO_FACTS, added: [G3]}})!.added, [G3]);
    });

    test('a record without a pending part is unchanged', () => {
        assert.equal(confirmPending([], CONFIRMED_G3), CONFIRMED_G3);
    });

    test('remove offers the file we made confirmed for deletion, with a pending entry there or not', () => {
        const all = {edit: {list: null, dropEmptyGroup: true}, deleteIfEmpty: true};
        assert.deepEqual(removeEntries(listed(G3, G4), {...CONFIRMED_G3, pending: PENDING_G4}), all);
        assert.deepEqual(removeEntries(listed(G3), {...CONFIRMED_G3, pending: PENDING_G4}), all);
    });

    test('remove tries the confirmed and the pending dirs', () => {
        assert.deepEqual(allDirs(record), [...DIRS, '/p']);
        assert.deepEqual(allDirs(CONFIRMED_G3), DIRS);
    });
});
