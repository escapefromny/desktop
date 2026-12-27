// What apply and remove refuse to touch: a read-only gtk.css, an overrides
// file that became a link, directories that are no longer empty or ours,
// and a home with nothing to install from.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {apply} from '../src/window-buttons/apply.js';
import {IMPORT_LINE} from '../src/window-buttons/gtk-css.js';
import {OUR_LAYOUT} from '../src/window-buttons/layout.js';
import {remove} from '../src/window-buttons/remove.js';
import {parseState, serializeState} from '../src/window-buttons/state.js';
import {CONFIG, DATA, DEFAULT_LAYOUT, EXT, FakeIo, OVERRIDES, STATE_PATH} from './window-buttons-fakes.js';
import {SHIPPED_FILES} from '../src/window-buttons/shipped.js';

const L = IMPORT_LINE;
const CSS3 = `${CONFIG}/gtk-3.0/gtk.css`;
const CSS4 = `${CONFIG}/gtk-4.0/gtk.css`;
const FLATPAK = `${DATA}/flatpak`;

describe('a read-only gtk.css', () => {
    test('apply leaves it alone and skips that toolkit; the other one applies', () => {
        const io = new FakeIo();
        io.putFile(CSS4, 'a {}\n', 0o444);
        const outcome = apply(io, EXT);
        assert.equal(outcome.errors.length, 1);
        assert.match(outcome.errors[0], /^gtk-4\.0: adding the import to .*: it is read-only; leaving it alone$/);
        assert.ok(io.logs.some(l => l.includes('read-only')));
        assert.equal(io.text(CSS4), 'a {}\n');
        assert.ok(!io.ops.includes(`write ${CSS4}`));
        assert.equal(io.text(CSS3), L + '\n');
        const state = parseState(io.text(STATE_PATH)).state;
        assert.deepEqual(state.flatpak!.added, ['xdg-config/gtk-3.0:ro']);
        assert.equal(io.layout, OUR_LAYOUT);
    });

    test('apply over a read-only gtk.css that already has the line is fine: nothing to write', () => {
        const io = new FakeIo();
        io.putFile(CSS4, `${L}\na {}\n`, 0o444);
        assert.deepEqual(apply(io, EXT), {errors: []});
        assert.equal(parseState(io.text(STATE_PATH)).state.flatpak!.added.length, 2);
    });

    test('a read-only target behind a link counts, not the link', () => {
        const io = new FakeIo();
        io.putFile('/dots/gtk.css', 'a {}\n', 0o400);
        io.putLink(CSS4, '/dots/gtk.css');
        assert.equal(apply(io, EXT).errors.length, 1);
        assert.equal(io.text('/dots/gtk.css'), 'a {}\n');
    });

    test('group- or other-write without owner-write is still read-only; owner-write alone is enough', () => {
        const ro = new FakeIo();
        ro.putFile(CSS4, 'a {}\n', 0o466);
        assert.equal(apply(ro, EXT).errors.length, 1);
        const rw = new FakeIo();
        rw.putFile(CSS4, 'a {}\n', 0o200);
        assert.deepEqual(apply(rw, EXT), {errors: []});
    });

    test('remove leaves our line in it, keeps that toolkit recorded with its files, and finishes once it is writable', () => {
        const io = new FakeIo();
        io.putFile(CSS4, 'a {}\n');
        apply(io, EXT);
        io.putFile(CSS4, `${L}\na {}\n`, 0o444);
        const outcome = remove(io);
        assert.equal(outcome.errors.length, 1);
        assert.match(outcome.errors[0], /^gtk-4\.0: removing: .* is read-only; make it writable/);
        assert.equal(io.text(CSS4), `${L}\na {}\n`);
        assert.equal(io.has(`${CONFIG}/gtk-4.0/escapefromny/window-buttons.css`), true);
        assert.deepEqual(Object.keys(parseState(io.text(STATE_PATH)).state.toolkits), ['gtk-4.0']);
        assert.equal(io.layout, DEFAULT_LAYOUT);
        io.putFile(CSS4, `${L}\na {}\n`, 0o644);
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.text(CSS4), 'a {}\n');
        assert.equal(io.has(STATE_PATH), false);
    });

    test('a read-only gtk.css we created is not deleted either', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.putFile(CSS4, `${L}\n`, 0o444);
        assert.equal(remove(io).errors.length, 1);
        assert.equal(io.text(CSS4), `${L}\n`);
    });

    test('a read-only gtk.css without our line is no problem for remove', () => {
        const io = new FakeIo();
        io.putFile(CSS4, 'a {}\n');
        apply(io, EXT);
        io.putFile(CSS4, 'a {}\n', 0o444);
        assert.deepEqual(remove(io), {errors: []});
    });
});

describe('Flatpak remove safety', () => {
    test('the directories apply created for the overrides are removed again', () => {
        const io = new FakeIo();
        const before = io.snapshot();
        apply(io, EXT);
        assert.equal(io.has(FLATPAK), true);
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.has(FLATPAK), false);
        assert.equal(io.snapshot(), before);
    });

    test('a created directory the user put something in stays, and so does the one above it', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.putFile(`${FLATPAK}/overrides/org.app.Id`, '[Context]\n');
        remove(io);
        assert.deepEqual(io.listDir(`${FLATPAK}/overrides`), ['org.app.Id']);
        assert.equal(io.has(FLATPAK), true);
    });

    test('directories that existed before apply stay, even when empty', () => {
        const io = new FakeIo();
        io.mkdirs(`${FLATPAK}/overrides`);
        apply(io, EXT);
        remove(io);
        assert.equal(io.has(`${FLATPAK}/overrides`), true);
        assert.equal(io.has(OVERRIDES), false);
    });

    test('a created directory that became a link is not removed', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.entries.delete(OVERRIDES);
        io.entries.delete(`${FLATPAK}/overrides`);
        io.mkdirs('/elsewhere');
        io.putLink(`${FLATPAK}/overrides`, '/elsewhere');
        remove(io);
        assert.deepEqual(io.entries.get(`${FLATPAK}/overrides`), {kind: 'symlink', target: '/elsewhere'});
        assert.equal(io.has('/elsewhere'), true);
    });

    test('an overrides file we created that the user turned into a link: the link and its target stay, our entries go', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.putFile('/dots/flatpak-global', io.text(OVERRIDES)!);
        io.putLink(OVERRIDES, '/dots/flatpak-global');
        assert.deepEqual(remove(io), {errors: []});
        assert.deepEqual(io.entries.get(OVERRIDES), {kind: 'symlink', target: '/dots/flatpak-global'});
        assert.equal(io.text('/dots/flatpak-global'), '');
        assert.equal(io.has(FLATPAK), true);
    });

    test('a record from before createdDirs: the directories stay', () => {
        const io = new FakeIo();
        apply(io, EXT);
        const old = JSON.parse(io.text(STATE_PATH)!) as {flatpak: Record<string, unknown>};
        delete old.flatpak.createdDirs;
        io.putFile(STATE_PATH, JSON.stringify(old));
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.has(OVERRIDES), false);
        assert.equal(io.has(`${FLATPAK}/overrides`), true);
    });

    test('created directories are removed deepest first, whatever order the record lists them in', () => {
        const io = new FakeIo();
        apply(io, EXT);
        const state = parseState(io.text(STATE_PATH)).state;
        state.flatpak!.createdDirs.reverse();
        io.putFile(STATE_PATH, serializeState(state));
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.has(FLATPAK), false);
    });
});

describe('a dangling overrides link', () => {
    test('remove notes it, clears the Flatpak record and still tries the dirs', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.entries.delete(OVERRIDES);
        io.putLink(OVERRIDES, '/gone/global');
        const listed: string[] = [];
        const list = io.listDir.bind(io);
        io.listDir = path => {
            listed.push(path);
            return list(path);
        };
        assert.deepEqual(remove(io), {errors: []});
        assert.ok(listed.includes(FLATPAK) && listed.includes(`${FLATPAK}/overrides`), 'the created dirs were tried');
        assert.ok(io.logs.some(l => l.includes(`${OVERRIDES} is a symlink to /gone/global`) && l.includes('no entries of ours')));
        assert.equal(io.has(STATE_PATH), false);
        assert.deepEqual(io.entries.get(OVERRIDES), {kind: 'symlink', target: '/gone/global'});
        assert.equal(io.has(FLATPAK), true);
        assert.ok(io.ops.includes(`delete ${CONFIG}/gtk-4.0/gtk.css`));
    });

    test('a dangling link for the overrides dir: noted the same way and the record cleared', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.entries.delete(OVERRIDES);
        io.entries.delete(`${FLATPAK}/overrides`);
        io.putLink(`${FLATPAK}/overrides`, '/gone');
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.has(STATE_PATH), false);
        assert.deepEqual(io.entries.get(`${FLATPAK}/overrides`), {kind: 'symlink', target: '/gone'});
        assert.equal(io.has(FLATPAK), true);
    });

    test('apply still counts it an error and changes nothing there', () => {
        const io = new FakeIo();
        io.putLink(OVERRIDES, '/gone/global');
        const outcome = apply(io, EXT);
        assert.deepEqual(outcome.errors.map(e => e.replace(/:.*/, '')), ['flatpak overrides']);
        assert.equal(parseState(io.text(STATE_PATH)).state.flatpak, null);
        assert.equal(io.layout, OUR_LAYOUT);
    });
});

describe('shipped files missing', () => {
    const drop = (io: FakeIo, t: 'gtk-3.0' | 'gtk-4.0', names = SHIPPED_FILES[t]) => {
        for (const name of names) io.entries.delete(`${EXT}/window-buttons/${t}/${name}`);
    };

    test('none at all: no directory is created and no state written', () => {
        const io = new FakeIo();
        const before = io.snapshot();
        drop(io, 'gtk-3.0');
        drop(io, 'gtk-4.0');
        const shipped = io.snapshot();
        assert.deepEqual(apply(io, EXT).errors.map(e => e.replace(/:.*/, '')), ['gtk-3.0', 'gtk-4.0']);
        assert.match(apply(io, EXT).errors[0], /our file \/ext\/window-buttons\/gtk-3\.0\/.* is missing/);
        assert.equal(io.snapshot(), shipped);
        assert.notEqual(shipped, before);
        assert.equal(io.layout, DEFAULT_LAYOUT);
    });

    test('one file of one toolkit: that toolkit gets nothing, not even its dirs or a record', () => {
        const io = new FakeIo();
        drop(io, 'gtk-3.0', [SHIPPED_FILES['gtk-3.0'][SHIPPED_FILES['gtk-3.0'].length - 1]]);
        assert.equal(apply(io, EXT).errors.length, 1);
        assert.equal(io.has(`${CONFIG}/gtk-3.0`), false);
        assert.deepEqual(Object.keys(parseState(io.text(STATE_PATH)).state.toolkits), ['gtk-4.0']);
        assert.equal(io.text(CSS4), L + '\n');
    });

    test('gone after an apply: the reconcile keeps what is recorded and touches nothing', () => {
        const io = new FakeIo();
        apply(io, EXT);
        const state = io.text(STATE_PATH);
        drop(io, 'gtk-4.0');
        io.ops = [];
        assert.equal(apply(io, EXT).errors.length, 1);
        assert.deepEqual(io.ops, []);
        assert.equal(io.text(STATE_PATH), state);
    });
});
