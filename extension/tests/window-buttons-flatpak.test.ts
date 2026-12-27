import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {addEntries, entryFor, grantFor, removeEntries, type FlatpakRecord} from '../src/window-buttons/flatpak.js';
import {NO_FACTS} from '../src/window-buttons/flatpak-record.js';
import type {KeyListView} from '../src/window-buttons/io.js';
import {TOOLKITS} from '../src/window-buttons/shipped.js';

const G3 = 'xdg-config/gtk-3.0:ro';
const G4 = 'xdg-config/gtk-4.0:ro';
const BOTH = TOOLKITS;

const listed = (...list: string[]): KeyListView => ({hasGroup: true, list});
const NO_KEY: KeyListView = {hasGroup: true, list: null};
const NO_GROUP: KeyListView = {hasGroup: false, list: null};

/** Adds, checks the new list, then removes from it and checks the user's list comes back. */
function roundTrip(view: KeyListView | null, list: string[]) {
    const add = addEntries(view, BOTH, null);
    assert.deepEqual(add.list, list);
    const removed = removeEntries(listed(...list), add.record!);
    assert.deepEqual(removed.edit?.list, view?.list ?? null);
    return {record: add.record!, removed};
}

describe('flatpak entries', () => {
    test('ours are read-only xdg-config grants', () => {
        assert.equal(entryFor('gtk-3.0'), G3);
        assert.equal(entryFor('gtk-4.0'), G4);
    });

    // Only an explicit xdg-config/gtk-N.0 lands in the app's own config dir, where GTK reads.
    const grants = [
        'xdg-config/gtk-4.0', 'xdg-config/gtk-4.0:ro', 'xdg-config/gtk-4.0:rw', 'xdg-config/gtk-4.0:create',
        'xdg-config/gtk-4.0/',
    ];
    for (const g of grants) {
        test(`"${g}" already grants gtk-4.0`, () => assert.equal(grantFor(['a', g], 'gtk-4.0'), 'granted'));
    }
    // These expose ~/.config at its host path, which GTK in the sandbox does not read.
    const notGrants = [
        'xdg-config', 'xdg-config:ro', 'home', 'home:ro', 'host', 'host:rw', '~/.config/gtk-4.0',
        '~/.config/gtk-4.0:ro', '~/.config', '~', '~/', ' home ',
        'xdg-config/gtk-3.0', 'xdg-config/gtk-4.0-extra', 'xdg-config/gtk', 'host-os', 'host-etc', 'home/x',
        '~/.config/gtk-3.0', '~/.configs', 'xdg-data', 'xdg-config/gtk-4.0:ro;', '',
    ];
    for (const g of notGrants) {
        test(`"${g}" does not grant gtk-4.0`, () => assert.equal(grantFor([g], 'gtk-4.0'), 'missing'));
    }
    // Items come exactly as GLib reads them, so as Flatpak sees them, and Flatpak does not
    // trim: `xdg-config/gtk-4.0 ` is a dir named `gtk-4.0 `, `:ro ` an unknown suffix and
    // ` xdg-config` an unknown location. None of them grants GTK's dir.
    const spacedGrants = [
        ' xdg-config/gtk-4.0:ro ', 'xdg-config/gtk-4.0 ', ' xdg-config/gtk-4.0', 'xdg-config/gtk-4.0:ro ',
        '\txdg-config/gtk-4.0', 'xdg-config/gtk-4.0/ ', 'xdg-config/gtk-4.0\t',
    ];
    for (const g of spacedGrants) {
        test(`${JSON.stringify(g)} (spaced) does not grant gtk-4.0`, () => assert.equal(grantFor([g], 'gtk-4.0'), 'missing'));
    }
    // A denial counts with its spaces trimmed: a visible attempt to deny is respected.
    for (const g of [
        '!xdg-config/gtk-4.0', '!xdg-config/gtk-4.0:ro', '!xdg-config', '!xdg-config/', ' !xdg-config ',
        '!xdg-config ', '\t!xdg-config/gtk-4.0', '!xdg-config/gtk-4.0:ro ',
    ]) {
        test(`"${g}" denies gtk-4.0, even next to a grant`, () => {
            assert.equal(grantFor([g], 'gtk-4.0'), 'denied');
            assert.equal(grantFor(['xdg-config/gtk-4.0', g], 'gtk-4.0'), 'denied');
        });
    }
    // A negation removes only its own grant; it does not revoke a separate xdg-config/gtk-N.0.
    for (const g of ['!home', '!host', '!~/.config', '!~', '!~/.config/gtk-4.0', '!xdg-config/gtk-3.0', '!host-os']) {
        test(`"${g}" denies nothing for gtk-4.0`, () => assert.equal(grantFor([g], 'gtk-4.0'), 'missing'));
    }
});

describe('addEntries', () => {
    test('a missing file: ours are the list, and the file, group and key are ours', () => {
        const {record, removed} = roundTrip(null, [G3, G4]);
        assert.deepEqual(record, {added: [G3, G4], createdFile: true, createdGroup: true, createdKey: true, createdDirs: []});
        assert.deepEqual(removed, {edit: {list: null, dropEmptyGroup: true}, deleteIfEmpty: true});
    });

    test('a file without the group: the group and key are ours, the file is not', () => {
        const {record, removed} = roundTrip(NO_GROUP, [G3, G4]);
        assert.deepEqual(record, {added: [G3, G4], createdFile: false, createdGroup: true, createdKey: true, createdDirs: []});
        assert.deepEqual(removed, {edit: {list: null, dropEmptyGroup: true}, deleteIfEmpty: false});
    });

    test('a group without the key: only the key is ours', () => {
        const {record, removed} = roundTrip(NO_KEY, [G3, G4]);
        assert.deepEqual(record, {added: [G3, G4], createdFile: false, createdGroup: false, createdKey: true, createdDirs: []});
        assert.deepEqual(removed, {edit: {list: null, dropEmptyGroup: false}, deleteIfEmpty: false});
    });

    test('an existing list (even an empty one) gets ours after the user\'s entries, which stay exactly', () => {
        for (const user of [[], ['home/Music'], ['foo ', ' b', 'a;b', 'c\\', ''], ['x', '', 'y']]) {
            const {record, removed} = roundTrip(listed(...user), [...user, G3, G4]);
            assert.deepEqual(record, {added: [G3, G4], createdFile: false, createdGroup: false, createdKey: false, createdDirs: []});
            assert.deepEqual(removed, {edit: {list: user, dropEmptyGroup: false}, deleteIfEmpty: false});
        }
    });

    test('entries already granted add nothing and record nothing', () => {
        for (const list of [[G3, G4], ['xdg-config/gtk-3.0:rw', 'xdg-config/gtk-4.0'], ['xdg-config/gtk-4.0:create', 'xdg-config/gtk-3.0']]) {
            assert.deepEqual(addEntries(listed(...list), BOTH, null), {list: null, record: null, denied: []}, list.join());
        }
    });

    test('home, host, ~/.config and a bare xdg-config still get our entries', () => {
        for (const list of [['home'], ['host'], ['xdg-config'], ['~/.config'], ['~/.config/gtk-4.0', '~/.config/gtk-3.0']]) {
            roundTrip(listed(...list), [...list, G3, G4]);
        }
    });

    test('one toolkit already granted: only the other is added and recorded', () => {
        const add = addEntries(listed('xdg-config/gtk-4.0'), BOTH, null);
        assert.deepEqual(add.list, ['xdg-config/gtk-4.0', G3]);
        assert.deepEqual(add.record!.added, [G3]);
        assert.deepEqual(add.pending, {...NO_FACTS, added: [G3]});
    });

    test('a negated entry adds nothing for that toolkit and reports it', () => {
        const add = addEntries(listed('!xdg-config/gtk-4.0'), BOTH, null);
        assert.deepEqual(add.list, ['!xdg-config/gtk-4.0', G3]);
        assert.deepEqual(add.denied, ['gtk-4.0']);
        assert.deepEqual(add.record!.added, [G3]);
        assert.deepEqual(addEntries(listed('!xdg-config'), BOTH, null), {list: null, record: null, denied: ['gtk-3.0', 'gtk-4.0']});
        const home = addEntries(listed('!home'), BOTH, null);
        assert.deepEqual(home.list, ['!home', G3, G4]);
        assert.deepEqual(home.denied, []);
    });

    test('a spaced grant is not one: ours is added after it, and remove leaves it as it was', () => {
        for (const spaced of ['xdg-config/gtk-4.0 ', ' xdg-config/gtk-4.0:ro', 'xdg-config/gtk-4.0:ro ']) {
            const {record, removed} = roundTrip(listed(spaced, 'xdg-config/gtk-3.0'), [spaced, 'xdg-config/gtk-3.0', G4]);
            assert.deepEqual(record.added, [G4], spaced);
            assert.deepEqual(removed.edit, {list: [spaced, 'xdg-config/gtk-3.0'], dropEmptyGroup: false}, spaced);
        }
    });

    test('a spaced denial still denies: nothing is added for it', () => {
        assert.deepEqual(addEntries(listed('!xdg-config '), BOTH, null), {list: null, record: null, denied: ['gtk-3.0', 'gtk-4.0']});
        const add = addEntries(listed(' !xdg-config/gtk-4.0:ro'), BOTH, null);
        assert.deepEqual(add.list, [' !xdg-config/gtk-4.0:ro', G3]);
        assert.deepEqual(add.denied, ['gtk-4.0']);
    });

    test('only the toolkits asked for are added', () => {
        assert.deepEqual(addEntries(null, ['gtk-4.0'], null).list, [G4]);
    });

    test('a reconcile on our own result changes nothing', () => {
        const first = addEntries(listed('home/Music'), BOTH, null);
        assert.deepEqual(addEntries(listed(...first.list!), BOTH, first.record), {list: null, record: first.record, denied: []});
    });

    test('an entry we added that the user took out is not added back', () => {
        const first = addEntries(null, BOTH, null);
        assert.deepEqual(addEntries(listed(G3), BOTH, first.record), {list: null, record: first.record, denied: []});
    });

    test('a toolkit added later merges into the record; only the new entry is pending', () => {
        const first = addEntries(listed('home/Music'), ['gtk-4.0'], null);
        const second = addEntries(listed(...first.list!), BOTH, first.record);
        assert.deepEqual(second.list, ['home/Music', G4, G3]);
        assert.deepEqual(second.pending, {...NO_FACTS, added: [G3]});
        assert.deepEqual(second.record, {added: [G4, G3], createdFile: false, createdGroup: false, createdKey: false, createdDirs: []});
        assert.deepEqual(removeEntries(listed(...second.list!), second.record!).edit, {list: ['home/Music'], dropEmptyGroup: false});
    });
});

describe('removeEntries after the user edited the file', () => {
    const record: FlatpakRecord = {added: [G3, G4], createdFile: true, createdGroup: true, createdKey: true, createdDirs: []};
    const ALL_OURS = {edit: {list: null, dropEmptyGroup: true}, deleteIfEmpty: true};

    test('entries the user added stay, and so does the key', () => {
        assert.deepEqual(removeEntries(listed(G3, 'xdg-run/foo', G4), record),
            {edit: {list: ['xdg-run/foo'], dropEmptyGroup: true}, deleteIfEmpty: true});
    });

    test('an entry the user already took out is simply not there to remove', () => {
        assert.deepEqual(removeEntries(listed(G4, 'home'), record).edit?.list, ['home']);
    });

    test('a duplicate of ours the user added: one occurrence goes, the other stays', () => {
        assert.deepEqual(removeEntries(listed(G3, G4, G4), record).edit?.list, [G4]);
    });

    test('a spaced variant of ours is the user\'s, not ours', () => {
        assert.deepEqual(removeEntries(listed(` ${G4}`, G3, G4, `${G3} `), record).edit?.list, [` ${G4}`, `${G3} `]);
    });

    test('our key, now empty, goes; the group and file go only if the IO layer finds them empty', () => {
        assert.deepEqual(removeEntries(listed(G3, G4), record), ALL_OURS);
    });

    test('a key we did not create stays even when empty', () => {
        const mine = {...record, createdKey: false};
        assert.deepEqual(removeEntries(listed(G3, G4), mine), {edit: {list: [], dropEmptyGroup: true}, deleteIfEmpty: true});
    });

    test('a group or file we did not create is not offered for deletion', () => {
        assert.deepEqual(removeEntries(listed(G3, G4), {...record, createdGroup: false, createdFile: false}),
            {edit: {list: null, dropEmptyGroup: false}, deleteIfEmpty: false});
    });

    test('our empty key with none of ours left still goes; a user entry keeps it', () => {
        assert.deepEqual(removeEntries(listed(), record), ALL_OURS);
        assert.deepEqual(removeEntries(listed(''), record), {edit: null, deleteIfEmpty: false});
        assert.deepEqual(removeEntries(listed('home'), record), {edit: null, deleteIfEmpty: false});
    });

    test('the key gone: a group of ours may go; nothing else to do', () => {
        assert.deepEqual(removeEntries(NO_KEY, record), ALL_OURS);
        assert.deepEqual(removeEntries(NO_KEY, {...record, createdGroup: false}), {edit: null, deleteIfEmpty: false});
        assert.deepEqual(removeEntries(NO_GROUP, record), {edit: null, deleteIfEmpty: false});
        assert.deepEqual(removeEntries(null, record), {edit: null, deleteIfEmpty: false});
    });

    test('none of ours there and the key not ours: nothing changes', () => {
        assert.deepEqual(removeEntries(listed('home'), {...record, createdKey: false}), {edit: null, deleteIfEmpty: false});
    });
});
