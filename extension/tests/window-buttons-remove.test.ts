import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {apply} from '../src/window-buttons/apply.js';
import {IMPORT_LINE} from '../src/window-buttons/gtk-css.js';
import {OUR_LAYOUT} from '../src/window-buttons/layout.js';
import {remove} from '../src/window-buttons/remove.js';
import {parseState} from '../src/window-buttons/state.js';
import {CONFIG, DEFAULT_LAYOUT, EXT, FakeIo, OVERRIDES, STATE_PATH} from './window-buttons-fakes.js';

const L = IMPORT_LINE;
const G3 = 'xdg-config/gtk-3.0:ro';
const G4 = 'xdg-config/gtk-4.0:ro';
const CSS3 = `${CONFIG}/gtk-3.0/gtk.css`;
const CSS4 = `${CONFIG}/gtk-4.0/gtk.css`;

/** Applies, then removes, and checks every byte came back. */
function roundTrip(setup: (io: FakeIo) => void) {
    const io = new FakeIo();
    setup(io);
    const before = io.snapshot();
    assert.deepEqual(apply(io, EXT), {errors: []});
    assert.notEqual(io.snapshot(), before);
    assert.deepEqual(remove(io), {errors: []});
    assert.equal(io.snapshot(), before);
    assert.equal(io.layout, DEFAULT_LAYOUT);
    return io;
}

describe('remove', () => {
    test('a fresh home comes back exactly: files, dirs, overrides, state, layout', () => {
        roundTrip(() => {});
    });

    test('hand-written gtk.css files (CRLF, BOM, no trailing newline) come back byte for byte', () => {
        roundTrip(io => {
            io.putFile(CSS3, '﻿/* mine */\r\nwindow { color: red; }\r\n', 0o600);
            io.putFile(CSS4, 'a {}\nb {}\r\nc {}');
        });
    });

    test('an empty gtk.css we did not create stays, empty', () => {
        roundTrip(io => io.putFile(CSS4, ''));
    });

    // Written as GLib writes key files, so it comes back byte for byte (GLib's normalizing is tested under gjs).
    test('existing overrides with other groups and comments come back exactly', () => {
        roundTrip(io => io.putFile(OVERRIDES, '# mine\n[Context]\n# note\nfilesystems=home/Music;\n\n[Environment]\nA=b\n'));
    });

    test('runs in reverse order: layout, Flatpak, import lines, our files, state', () => {
        const io = new FakeIo();
        io.putFile(CSS4, 'a {}\n');
        apply(io, EXT);
        io.ops = [];
        remove(io);
        const kinds = io.ops.map(op => {
            if (op.startsWith('setLayout')) return 'layout';
            if (op.includes('/flatpak/')) return 'flatpak';
            if (op.endsWith('/gtk.css')) return 'css';
            if (op.includes('/.local/state/')) return 'state';
            if (op.includes('/escapefromny/') || op.endsWith('/escapefromny')) return 'files';
            return null;
        }).filter(k => k !== null);
        const order = kinds.filter((k, i) => k !== kinds[i - 1]);
        // gtk-3.0 then gtk-4.0, each css then files.
        assert.deepEqual(order, ['layout', 'flatpak', 'css', 'files', 'css', 'files', 'state']);
    });

    test('a gtk.css we created keeps the rules the user added; only our line goes', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.putFile(CSS4, `${L}\nwindow { color: red; }\n`);
        remove(io);
        assert.equal(io.text(CSS4), 'window { color: red; }\n');
        assert.equal(io.has(`${CONFIG}/gtk-4.0`), true);
    });

    test('a gtk.css we created that is left with only a BOM is deleted', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.putFile(CSS4, `﻿${L}\n`);
        remove(io);
        assert.equal(io.has(CSS4), false);
    });

    test('a gtk.css we created that the user turned into a link is not deleted', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.putFile('/dots/gtk.css', `${L}\n`);
        io.putLink(CSS4, '/dots/gtk.css');
        remove(io);
        assert.deepEqual(io.entries.get(CSS4), {kind: 'symlink', target: '/dots/gtk.css'});
        assert.equal(io.text('/dots/gtk.css'), '');
    });

    test('a symlinked gtk.css is edited at its target and stays a link', () => {
        const io = roundTrip(io => {
            io.putFile('/dots/gtk4.css', 'a {}');
            io.putLink(CSS4, '../../../../dots/gtk4.css');
        });
        assert.equal(io.text('/dots/gtk4.css'), 'a {}');
    });

    test('files the user put in our directory stay, with the directory', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.putFile(`${CONFIG}/gtk-4.0/escapefromny/mine.css`, 'x');
        assert.deepEqual(remove(io), {errors: []});
        assert.deepEqual(io.listDir(`${CONFIG}/gtk-4.0/escapefromny`), ['mine.css']);
        assert.equal(io.has(`${CONFIG}/gtk-3.0`), false);
    });

    test('a gtk-N.0 we created keeps what the user put in it', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.putFile(`${CONFIG}/gtk-4.0/settings.ini`, 'x');
        remove(io);
        assert.deepEqual(io.listDir(`${CONFIG}/gtk-4.0`), ['settings.ini']);
    });

    test('a layout the user changed while we were on is left; the record still clears', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.layout = ':close';
        io.layoutWrites = [];
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.layout, ':close');
        assert.deepEqual(io.layoutWrites, []);
        assert.equal(io.has(STATE_PATH), false);
    });

    test('a saved layout equal to ours writes nothing', () => {
        const io = new FakeIo();
        io.layout = OUR_LAYOUT;
        apply(io, EXT);
        remove(io);
        assert.deepEqual(io.layoutWrites, []);
        assert.equal(io.layout, OUR_LAYOUT);
    });

    test('Flatpak entries come out even when flatpak is no longer installed', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.flatpak = false;
        remove(io);
        assert.equal(io.has(OVERRIDES), false);
    });

    test('Flatpak: only our entries come out after the user edited the list', () => {
        const io = new FakeIo();
        io.putFile(OVERRIDES, '[Context]\nfilesystems=home/Music;\n');
        apply(io, EXT);
        io.putFile(OVERRIDES, `[Context]\nfilesystems=home/Music;${G4};xdg-run/x;${G3};${G3};\n`);
        remove(io);
        assert.equal(io.text(OVERRIDES), `[Context]\nfilesystems=home/Music;xdg-run/x;${G3};\n`);
    });

    test('no state: import lines and our files go; layout, Flatpak and gtk.css files stay', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.entries.delete(STATE_PATH);
        io.layoutWrites = [];
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.text(CSS3), '');
        assert.equal(io.text(CSS4), '');
        assert.equal(io.has(`${CONFIG}/gtk-4.0/escapefromny`), false);
        assert.equal(io.text(OVERRIDES), `[Context]\nfilesystems=${G3};${G4};\n`);
        assert.equal(io.layout, OUR_LAYOUT);
        assert.deepEqual(io.layoutWrites, []);
        assert.equal(io.has(STATE_PATH), false);
    });

    for (const [what, text] of [['corrupt JSON', '{oops'], ['a wrong version', '{"version":2}'], ['a wrong shape', '{"version":1,"toolkits":[]}']]) {
        test(`${what}: import lines and our files go; nothing else; the state is moved aside`, () => {
            const io = new FakeIo();
            apply(io, EXT);
            io.putFile(STATE_PATH, text);
            assert.deepEqual(remove(io), {errors: []});
            assert.equal(io.text(CSS4), '');
            assert.equal(io.has(`${CONFIG}/gtk-4.0/escapefromny`), false);
            assert.equal(io.has(OVERRIDES), true);
            assert.equal(io.layout, OUR_LAYOUT);
            assert.equal(io.has(STATE_PATH), false);
            assert.equal(io.text(`${STATE_PATH}.corrupt`), text);
            assert.ok(io.logs.some(l => l.includes('unreadable state')));
        });
    }

    test('a dangling gtk.css link has no line to remove: noted, and our files still go', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.entries.delete(CSS3);
        io.putLink(CSS3, '/gone.css');
        assert.deepEqual(remove(io), {errors: []});
        assert.ok(io.logs.some(l => l.includes(`${CSS3} is a symlink to /gone.css, which does not exist; no import line to remove`)));
        assert.equal(io.has(`${CONFIG}/gtk-3.0/escapefromny`), false);
        assert.deepEqual(io.entries.get(CSS3), {kind: 'symlink', target: '/gone.css'});
        assert.equal(io.has(CSS4), false);
        assert.equal(io.layout, DEFAULT_LAYOUT);
        assert.equal(io.has(STATE_PATH), false);
    });

    test('a dangling gtk.css link in a gtk-N.0 we created: our files go, the dir stays (the link is in it)', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.entries.delete(CSS3);
        io.putLink(CSS3, '/gone.css');
        remove(io);
        assert.deepEqual(io.listDir(`${CONFIG}/gtk-3.0`), ['gtk.css']);
    });

    test('a dangling gtk-N.0 link has nothing of ours to remove: noted, not an error', () => {
        const io = new FakeIo();
        apply(io, EXT);
        for (const p of [...io.entries.keys()]) if (p.startsWith(`${CONFIG}/gtk-3.0`)) io.entries.delete(p);
        io.putLink(`${CONFIG}/gtk-3.0`, '/gone-dir');
        assert.deepEqual(remove(io), {errors: []});
        assert.ok(io.logs.some(l => l.includes('which does not exist; nothing of ours to remove there')));
        assert.equal(io.has(STATE_PATH), false);
    });

    test('a gtk.css that is a directory is still an error; the toolkit stays recorded', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.entries.delete(CSS3);
        io.mkdirs(CSS3);
        assert.equal(remove(io).errors.length, 1);
        const state = parseState(io.text(STATE_PATH));
        assert.deepEqual(Object.keys(state.state.toolkits), ['gtk-3.0']);
    });

    test('a failing layout write keeps the layout record for a rerun', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.failures.add('setLayout');
        assert.equal(remove(io).errors.length, 1);
        const state = parseState(io.text(STATE_PATH)).state;
        assert.deepEqual(state.layout, {saved: DEFAULT_LAYOUT, set: OUR_LAYOUT});
        assert.deepEqual(state.toolkits, {});
        io.failures.clear();
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.layout, DEFAULT_LAYOUT);
        assert.equal(io.has(STATE_PATH), false);
    });

    test('a failing Flatpak write keeps the Flatpak record', () => {
        const io = new FakeIo();
        io.putFile(OVERRIDES, '[Context]\nfilesystems=a;\n');
        apply(io, EXT);
        io.failures.add(`write ${OVERRIDES}`);
        assert.equal(remove(io).errors.length, 1);
        assert.deepEqual(parseState(io.text(STATE_PATH)).state.flatpak!.added, [G3, G4]);
    });

    test('removing twice is harmless', () => {
        const io = new FakeIo();
        apply(io, EXT);
        remove(io);
        const after = io.snapshot();
        io.ops = [];
        assert.deepEqual(remove(io), {errors: []});
        assert.deepEqual(io.ops, []);
        assert.equal(io.snapshot(), after);
    });

    test('remove with nothing ever applied changes nothing', () => {
        const io = new FakeIo();
        io.putFile(CSS4, 'a {}\n');
        const before = io.snapshot();
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.snapshot(), before);
        assert.deepEqual(io.ops, []);
    });
});
