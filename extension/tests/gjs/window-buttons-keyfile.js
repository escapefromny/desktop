// Tests the Flatpak overrides edit against GLib's own key-file code, the
// code Flatpak reads `overrides/global` with: what apply leaves is checked
// by reading the file back with GLib.KeyFile, and an apply then remove must
// give the user's list back as GLib reads it. Runs against a scratch HOME,
// with the same guard and setup as window-buttons-io.js (see there, and
// `just test-window-buttons`).

import GLib from 'gi://GLib';
import System from 'system';

import {apply, cleanUp, DATA, EXT, fresh, OVERRIDES, remove, STATE_FILE, withFlatpak, WORK} from './window-buttons-env.js';
import {check, exists, finish, isLink, link, modeOf, put, text} from './window-buttons-harness.js';

const G3 = 'xdg-config/gtk-3.0:ro';
const G4 = 'xdg-config/gtk-4.0:ro';
const FLAGS = GLib.KeyFileFlags.KEEP_COMMENTS | GLib.KeyFileFlags.KEEP_TRANSLATIONS;
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** `[Context] filesystems` of `content` as GLib reads it: a list, `null` (no group or key), or `ERR`. */
function glibList(content) {
    if (content === null) return null;
    const keyFile = new GLib.KeyFile();
    try {
        keyFile.load_from_bytes(new GLib.Bytes(new TextEncoder().encode(content)), FLAGS);
        if (!keyFile.has_group('Context') || !keyFile.get_keys('Context')[0].includes('filesystems')) return null;
        return keyFile.get_string_list('Context', 'filesystems');
    } catch {
        return 'ERR';
    }
}

function flatpakRecord() {
    const state = text(STATE_FILE);
    return state === null ? null : JSON.parse(state).flatpak;
}

/** A fresh scratch home with flatpak "installed" and `content` as the overrides (`null`: none). */
function setUp(content) {
    const io = fresh();
    withFlatpak(true);
    if (content !== null) put(OVERRIDES, content);
    return io;
}

/**
 * Applies and removes over `content`: GLib must then read the user's list
 * plus ours, then the user's list again. Returns the file after each step.
 */
function roundTrip(what, content, ours = [G3, G4]) {
    const io = setUp(content);
    const user = glibList(content) ?? [];
    const applied = apply(io, EXT);
    const afterApply = text(OVERRIDES);
    check(applied.errors.length === 0 && same(glibList(afterApply), [...user, ...ours]),
        `${what}: after apply GLib reads ${JSON.stringify([...user, ...ours])} (got ${JSON.stringify(glibList(afterApply))})`);
    const removed = remove(io);
    const afterRemove = text(OVERRIDES);
    check(removed.errors.length === 0 && same(glibList(afterRemove), glibList(content)),
        `${what}: after remove GLib reads the user's ${JSON.stringify(glibList(content))} again (got ${JSON.stringify(glibList(afterRemove))})`);
    return {afterApply, afterRemove};
}

// -- The key-file layer itself ----------------------------------------------

{
    const {readKeyList, editKeyList} = await import('../../build/window-buttons/gio-keyfile.js');
    check(same(readKeyList('', 'Context', 'filesystems'), {hasGroup: false, list: null}), 'readKeyList: no group');
    check(same(readKeyList('[Context]\nx=1\n', 'Context', 'filesystems'), {hasGroup: true, list: null}), 'readKeyList: no key');
    check(same(readKeyList('[Context]\nfilesystems=a;b\n', 'Context', 'filesystems'), {hasGroup: true, list: ['a', 'b']}),
        'readKeyList: the list');
    let threw = false;
    try {
        readKeyList('[Context]\nfilesystems=a\\\n', 'Context', 'filesystems');
    } catch {
        threw = true;
    }
    check(threw, 'readKeyList throws for a value GLib cannot read');
    const edit = (t, e) => editKeyList(t, 'Context', 'filesystems', e);
    check(edit(null, {list: ['a'], dropEmptyGroup: false}) === '[Context]\nfilesystems=a;\n', 'editKeyList: a new file');
    check(edit('[Context]\nfilesystems=a;\n', {list: null, dropEmptyGroup: false}) === '[Context]\n', 'editKeyList: key deleted, group kept');
    check(edit('[A]\nx=1\n[Context]\nfilesystems=a;\n', {list: null, dropEmptyGroup: true}) === '[A]\nx=1\n',
        'editKeyList: key and empty group deleted');
    check(edit('[Context]\n# c\nfilesystems=a;\n', {list: null, dropEmptyGroup: true}) === '[Context]\n# c\n',
        'editKeyList: a group with a comment is kept');
    check(edit('[Context]\nfilesystems=a;\nb=1\n', {list: null, dropEmptyGroup: true}) === '[Context]\nb=1\n',
        'editKeyList: a group with a key is kept');
    check(edit('[Context]\nfilesystems=a;\n', {list: [], dropEmptyGroup: true}) === '[Context]\nfilesystems=\n',
        'editKeyList: an empty list is written as an empty value');
    check(edit('[Context]\n', {list: null, dropEmptyGroup: false}) === '[Context]\n', 'editKeyList: deleting a missing key is a no-op');
    check(edit('[A]\nx=1\n\n[Context]\nfilesystems=a;\n\n[B]\ny=1\n', {list: null, dropEmptyGroup: true}) === '[A]\nx=1\n\n[B]\ny=1\n',
        'editKeyList: an emptied group between two others is deleted');
    check(edit('[Context]\nfilesystems=a;\n[B]\ny=1\n', {list: null, dropEmptyGroup: true}) === '[B]\ny=1\n',
        'editKeyList: an emptied group before another is deleted');
    check(edit('[Context]\n# c\nfilesystems=a;\n\n[B]\ny=1\n', {list: null, dropEmptyGroup: true}) === '[Context]\n# c\n\n[B]\ny=1\n',
        'editKeyList: a group with a comment and another group after it is kept');
}

// -- The value as GLib reads it ------------------------------------------------

{
    const r = roundTrip('trailing whitespace after the value', '[Context]\nfilesystems=foo \n');
    check(r.afterApply === `[Context]\nfilesystems=foo ;${G3};${G4};\n`, 'trailing whitespace stays part of the user\'s item');
    check(r.afterRemove === '[Context]\nfilesystems=foo ;\n', 'trailing whitespace: the user\'s item, then a `;` from GLib');
}
roundTrip('spaces around items and =', '[Context]\nfilesystems = a ; b \n');
{
    const r = roundTrip('escaped semicolons and backslashes', '[Context]\nfilesystems=a\\;b;c\\\\;d\\;\n');
    check(same(glibList(r.afterRemove), ['a;b', 'c\\', 'd;']), 'escapes: the items are a;b, c\\ and d;');
}
roundTrip('escapes GLib rewrites (\\s, \\t)', '[Context]\nfilesystems=a\\tb;\\sx;\n');
roundTrip('an empty value', '[Context]\nfilesystems=\n');
roundTrip('a lone ;', '[Context]\nfilesystems=;\n');
roundTrip('an empty item in the middle', '[Context]\nfilesystems=a;;b\n');
roundTrip('no trailing ;', '[Context]\nfilesystems=home/Music\n');

for (const [what, content] of [
    ['a trailing lone backslash', '[Context]\nfilesystems=foo\\\n'],
    ['an unknown escape', '[Context]\nfilesystems=a\\qb;\n'],
    ['a line that is not a key file line', 'not a key file\n[Context]\nfilesystems=a;\n'],
    ['a BOM (GLib refuses it)', '﻿[Context]\nfilesystems=a;\n'],
]) {
    const io = setUp(content);
    const outcome = apply(io, EXT);
    check(outcome.errors.length === 1 && outcome.errors[0].startsWith('flatpak overrides: '),
        `${what}: apply reports one Flatpak error (${outcome.errors})`);
    check(text(OVERRIDES) === content && flatpakRecord() === null, `${what}: the file is unchanged and nothing is recorded`);
    check(exists(`${GLib.getenv('XDG_CONFIG_HOME')}/gtk-4.0/gtk.css`), `${what}: the rest is still applied`);
    check(remove(io).errors.length === 0 && text(OVERRIDES) === content, `${what}: remove leaves it alone too`);
}
{
    // A file that stops parsing after apply: remove changes nothing and keeps the record for a rerun.
    const io = setUp('[Context]\nfilesystems=home;\n');
    apply(io, EXT);
    const broken = `${text(OVERRIDES)}filesystems=oops\\\n`;
    put(OVERRIDES, broken);
    const outcome = remove(io);
    check(outcome.errors.length === 1 && text(OVERRIDES) === broken && same(flatpakRecord()?.added, [G3, G4]),
        'unparseable on remove: an error, the file unchanged, the record kept');
    put(OVERRIDES, `[Context]\nfilesystems=home;${G3};${G4};\n`);
    check(remove(io).errors.length === 0 && text(OVERRIDES) === '[Context]\nfilesystems=home;\n', 'readable again: remove finishes');
}

// -- Comments, other groups and keys ---------------------------------------------

{
    const original = '# top\n[Environment]\nFOO=bar\n\n# c\n[Context]\n# k\nshared=network;\nfilesystems=home;\n\n[X]\ny=1\nName[de]=x\n';
    const r = roundTrip('comments, other groups and keys, translations', original);
    check(r.afterApply === original.replace('filesystems=home;', `filesystems=home;${G3};${G4};`),
        'comments, other groups and keys: only our entries are added');
    check(r.afterRemove === original, 'comments, other groups and keys: remove gives the file back byte for byte');
}
{
    const r = roundTrip('a filesystems key in another group', '[Other]\nfilesystems=home;\n');
    check(r.afterRemove === '[Other]\nfilesystems=home;\n\n', 'another group\'s key: untouched (GLib keeps the blank line it put before our group)');
}
{
    const r = roundTrip('CRLF line endings', '[Context]\r\nfilesystems=host-os;\r\n');
    check(r.afterRemove === '[Context]\nfilesystems=host-os;\n', 'CRLF: GLib writes LF');
}
{
    const r = roundTrip('duplicate [Context] groups', '[Context]\nfilesystems=a;\n[Other]\nq=1\n[Context]\nshared=network;\n');
    check(r.afterRemove === '[Context]\nfilesystems=a;\nshared=network;\n[Other]\nq=1\n', 'duplicate groups: GLib merges them');
}

// -- Missing file, group or key ----------------------------------------------

{
    const io = setUp(null);
    apply(io, EXT);
    check(text(OVERRIDES) === `[Context]\nfilesystems=${G3};${G4};\n`, 'missing file: created with our list');
    const rec = flatpakRecord();
    check(rec.createdFile && rec.createdGroup && rec.createdKey && !('separatorAfter' in rec) && !('padding' in rec),
        'missing file: the file, group and key are recorded as ours; no separator fields');
    remove(io);
    check(!exists(OVERRIDES) && !exists(`${DATA}/flatpak`), 'missing file: remove deletes it and the dirs it made');
}
{
    const r = roundTrip('missing group', '[Environment]\nFOO=bar\n');
    check(r.afterApply === `[Environment]\nFOO=bar\n\n[Context]\nfilesystems=${G3};${G4};\n`, 'missing group: appended');
    check(r.afterRemove === '[Environment]\nFOO=bar\n\n', 'missing group: removed again (the blank line before it stays)');
}
{
    const r = roundTrip('missing key', '[Context]\nshared=network;\n# note\n\n[Session Bus Policy]\norg.x=talk\n');
    check(r.afterRemove === '[Context]\nshared=network;\n# note\n\n[Session Bus Policy]\norg.x=talk\n',
        'missing key: added after the last key and removed again, byte for byte');
}
{
    const r = roundTrip('an empty file', '');
    check(r.afterRemove === '' && exists(OVERRIDES), 'an empty file we did not create stays, empty');
}
{
    // We made the file; the user then put a comment in our group: the group and file stay.
    const io = setUp(null);
    apply(io, EXT);
    put(OVERRIDES, `[Context]\n# mine\nfilesystems=${G3};${G4};\n`);
    remove(io);
    check(text(OVERRIDES) === '[Context]\n# mine\n', 'a comment in our group keeps the group and the file');
    // And a key the user added to it.
    apply(io, EXT);
    put(OVERRIDES, `[Context]\nfilesystems=${G3};${G4};\nshared=network;\n`);
    remove(io);
    check(text(OVERRIDES) === '[Context]\nshared=network;\n', 'a key in our group keeps the group and the file');
}

{
    // We made the file; Flatpak (or the user) then added a group after ours: remove takes out
    // only our [Context], wherever it sits, and leaves the user's groups as they were.
    const created = (what, wrap, expected) => {
        const io = setUp(null);
        apply(io, EXT);
        put(OVERRIDES, wrap(text(OVERRIDES)));
        const outcome = remove(io);
        const after = text(OVERRIDES);
        check(outcome.errors.length === 0 && after === expected && flatpakRecord() === null,
            `${what}: remove leaves ${JSON.stringify(expected)} (got ${JSON.stringify(after)})`);
    };
    created('a group appended after ours with a blank line', o => `${o}\n[Environment]\nFOO=1\n`, '[Environment]\nFOO=1\n');
    created('a group appended after ours without a blank line', o => `${o}[Environment]\nFOO=1\n`, '[Environment]\nFOO=1\n');
    created('[Session Bus Policy] appended after ours', o => `${o}\n[Session Bus Policy]\norg.x.Y=talk\n`,
        '[Session Bus Policy]\norg.x.Y=talk\n');
    created('ours between two of the user\'s groups', o => `[Environment]\nFOO=1\n\n${o}\n[Session Bus Policy]\norg.x.Y=talk\n`,
        '[Environment]\nFOO=1\n\n[Session Bus Policy]\norg.x.Y=talk\n');
    // GLib keeps a comment above a group with the lines before it, so removing the group never
    // takes the comment: it stays where it was and our empty header goes.
    created('a comment above ours, between two groups', o => `[A]\nx=1\n\n# mine\n${o}\n[Environment]\nFOO=1\n`,
        '[A]\nx=1\n\n# mine\n[Environment]\nFOO=1\n');
    created('a comment at the top of the file, above ours', o => `# mine\n${o}\n[Environment]\nFOO=1\n`,
        '# mine\n[Environment]\nFOO=1\n');
    created('a comment in ours, a group after it', o => `${o.replace('[Context]\n', '[Context]\n# mine\n')}\n[Environment]\nFOO=1\n`,
        '[Context]\n# mine\n\n[Environment]\nFOO=1\n');
}

// -- Entries the user already had --------------------------------------------

{
    roundTrip('one grant already there', '[Context]\nfilesystems=xdg-config/gtk-4.0;home;\n', [G3]);
    check(same(flatpakRecord(), null), 'one grant already there: nothing left recorded after remove');
    const io = setUp(`[Context]\nfilesystems=${G4};${G3};\n`);
    apply(io, EXT);
    check(text(OVERRIDES) === `[Context]\nfilesystems=${G4};${G3};\n` && flatpakRecord() === null,
        'our exact entries already there: nothing added, nothing recorded');
    remove(io);
    check(text(OVERRIDES) === `[Context]\nfilesystems=${G4};${G3};\n`, 'the user\'s copies of our entries are not removed');
}
{
    // GLib hands over `xdg-config/gtk-4.0 ` with its space, and so does Flatpak, to which it is
    // another dir: not a grant, so ours goes in after it, and remove leaves the user's item.
    const r = roundTrip('a spaced grant', '[Context]\nfilesystems=xdg-config/gtk-4.0 ;\n');
    check(r.afterApply === `[Context]\nfilesystems=xdg-config/gtk-4.0 ;${G3};${G4};\n`, 'a spaced grant: both of ours added');
    check(r.afterRemove === '[Context]\nfilesystems=xdg-config/gtk-4.0 ;\n', 'a spaced grant: the user\'s item stays as it was');
    // A spaced denial is still a denial: nothing is added for that toolkit.
    const io = setUp('[Context]\nfilesystems=!xdg-config/gtk-4.0 ;\n');
    const outcome = apply(io, EXT);
    check(text(OVERRIDES) === `[Context]\nfilesystems=!xdg-config/gtk-4.0 ;${G3};\n` && same(flatpakRecord()?.added, [G3]),
        `a spaced denial: only gtk-3.0 is added (${outcome.errors})`);
    remove(io);
    check(text(OVERRIDES) === '[Context]\nfilesystems=!xdg-config/gtk-4.0 ;\n', 'a spaced denial: remove gives the file back');
}
{
    const io = setUp('[Context]\nfilesystems=home;\n');
    apply(io, EXT);
    put(OVERRIDES, `[Context]\nfilesystems=${G3};home;${G4};${G4};\n`);
    remove(io);
    check(text(OVERRIDES) === `[Context]\nfilesystems=home;${G4};\n`, 'a duplicate the user added: one occurrence of ours goes');
}

// -- The file itself ----------------------------------------------------------

{
    const io = setUp(null);
    put(`${WORK}/dots/global`, '[Context]\nfilesystems=home;\n', 0o600);
    link(OVERRIDES, `${WORK}/dots/global`);
    apply(io, EXT);
    check(isLink(OVERRIDES) && glibList(text(`${WORK}/dots/global`)).length === 3 && modeOf(`${WORK}/dots/global`) === 0o600,
        'a linked overrides file: the target is edited, its mode kept, the link stays');
    remove(io);
    check(isLink(OVERRIDES) && text(`${WORK}/dots/global`) === '[Context]\nfilesystems=home;\n', 'linked: remove edits the target back');
}
{
    const io = setUp(null);
    link(OVERRIDES, '/nonexistent-efny/global');
    const outcome = apply(io, EXT);
    check(outcome.errors.length === 1 && outcome.errors[0].startsWith('flatpak overrides: ') && flatpakRecord() === null,
        'a dangling overrides link on apply: an error, nothing recorded');
    check(remove(io).errors.length === 0 && isLink(OVERRIDES), 'a dangling overrides link: remove leaves it, no error');
}

cleanUp();
System.exit(finish() === 0 ? 0 : 1);
