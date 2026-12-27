import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {apply, resetNotes} from '../src/window-buttons/apply.js';
import {IMPORT_LINE} from '../src/window-buttons/gtk-css.js';
import {OUR_LAYOUT} from '../src/window-buttons/layout.js';
import {SHIPPED_FILES} from '../src/window-buttons/shipped.js';
import {parseState, type State} from '../src/window-buttons/state.js';
import {CONFIG, DATA, DEFAULT_LAYOUT, EXT, FakeIo, OVERRIDES, STATE_PATH} from './window-buttons-fakes.js';

const L = IMPORT_LINE;
const G3 = 'xdg-config/gtk-3.0:ro';
const G4 = 'xdg-config/gtk-4.0:ro';

function stateOf(io: FakeIo): State {
    const loaded = parseState(io.text(STATE_PATH));
    assert.equal(loaded.status, 'ok');
    return loaded.state;
}

describe('apply', () => {
    test('a fresh home: our files, the import lines, Flatpak, the layout, the record', () => {
        const io = new FakeIo();
        assert.deepEqual(apply(io, EXT), {errors: []});
        for (const t of ['gtk-3.0', 'gtk-4.0'] as const) {
            for (const name of SHIPPED_FILES[t]) assert.equal(io.text(`${CONFIG}/${t}/escapefromny/${name}`), `${t}/${name}`);
            assert.equal(io.text(`${CONFIG}/${t}/gtk.css`), L + '\n');
        }
        assert.equal(io.text(OVERRIDES), `[Context]\nfilesystems=${G3};${G4};\n`);
        assert.equal(io.layout, OUR_LAYOUT);
        assert.deepEqual(stateOf(io), {
            version: 1,
            toolkits: {'gtk-3.0': {createdCss: true, createdDir: true}, 'gtk-4.0': {createdCss: true, createdDir: true}},
            layout: {saved: DEFAULT_LAYOUT, set: OUR_LAYOUT},
            flatpak: {
                added: [G3, G4], createdFile: true, createdGroup: true, createdKey: true,
                createdDirs: [`${DATA}/flatpak/overrides`, `${DATA}/flatpak`],
            },
            snaps: [],
        });
    });

    test('runs in order: what it creates recorded, our files, import lines, then each outside change recorded before it is made and confirmed after', () => {
        const io = new FakeIo();
        apply(io, EXT);
        const kinds = io.ops.map(op => {
            if (op.includes('/escapefromny/') && op.startsWith('copy')) return 'files';
            if (op.endsWith('/gtk.css')) return 'css';
            if (op.includes('/flatpak/')) return 'flatpak';
            if (op.startsWith('setLayout')) return 'layout';
            if (op.includes('/.local/state/')) return 'state';
            return null;
        }).filter(k => k !== null);
        const order = kinds.filter((k, i) => k !== kinds[i - 1]);
        assert.deepEqual(order, ['state', 'files', 'css', 'state', 'flatpak', 'state', 'layout', 'state']);
        assert.ok(!io.text(STATE_PATH)!.includes('pending'));
    });

    test('an existing gtk.css gets the line on top; nothing else changes; not marked created', () => {
        const io = new FakeIo();
        io.putFile(`${CONFIG}/gtk-4.0/gtk.css`, 'window { color: red; }\r\n/* end */', 0o600);
        apply(io, EXT);
        assert.equal(io.text(`${CONFIG}/gtk-4.0/gtk.css`), `${L}\r\nwindow { color: red; }\r\n/* end */`);
        assert.deepEqual(stateOf(io).toolkits['gtk-4.0'], {createdCss: false, createdDir: false});
        assert.deepEqual(stateOf(io).toolkits['gtk-3.0'], {createdCss: true, createdDir: true});
    });

    test('a gtk.css that already has the line is not written', () => {
        const io = new FakeIo();
        io.putFile(`${CONFIG}/gtk-4.0/gtk.css`, `a {}\n${L}\n`);
        apply(io, EXT);
        assert.equal(io.text(`${CONFIG}/gtk-4.0/gtk.css`), `a {}\n${L}\n`);
        assert.ok(!io.ops.includes(`write ${CONFIG}/gtk-4.0/gtk.css`));
    });

    test('a reconcile changes nothing, not even our identical shipped files', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.ops = [];
        assert.deepEqual(apply(io, EXT), {errors: []});
        assert.deepEqual(io.ops, []);
    });

    test('a reconcile refreshes only the shipped files that differ', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.putFile(`${EXT}/window-buttons/gtk-4.0/window-buttons.css`, 'v2');
        io.putFile(`${CONFIG}/gtk-3.0/escapefromny/close.svg`, 'edited');
        io.entries.delete(`${CONFIG}/gtk-3.0/escapefromny/zoom.svg`);
        io.ops = [];
        apply(io, EXT);
        assert.equal(io.text(`${CONFIG}/gtk-4.0/escapefromny/window-buttons.css`), 'v2');
        assert.equal(io.text(`${CONFIG}/gtk-3.0/escapefromny/close.svg`), 'gtk-3.0/close.svg');
        assert.deepEqual(io.ops.sort(), [
            `copy ${CONFIG}/gtk-3.0/escapefromny/close.svg`,
            `copy ${CONFIG}/gtk-3.0/escapefromny/zoom.svg`,
            `copy ${CONFIG}/gtk-4.0/escapefromny/window-buttons.css`,
        ]);
    });

    test('an installed file that cannot be read is copied over', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.failures.add(`read ${CONFIG}/gtk-4.0/escapefromny/close.svg`);
        io.ops = [];
        assert.deepEqual(apply(io, EXT), {errors: []});
        assert.deepEqual(io.ops, [`copy ${CONFIG}/gtk-4.0/escapefromny/close.svg`]);
    });

    test('a reconcile leaves a layout the user changed while we were on', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.layout = ':close';
        apply(io, EXT);
        assert.equal(io.layout, ':close');
        assert.deepEqual(stateOf(io).layout, {saved: DEFAULT_LAYOUT, set: OUR_LAYOUT});
    });

    test('a layout that already is ours is recorded and not written', () => {
        const io = new FakeIo();
        io.layout = OUR_LAYOUT;
        apply(io, EXT);
        assert.deepEqual(io.layoutWrites, []);
        assert.deepEqual(stateOf(io).layout, {saved: OUR_LAYOUT, set: OUR_LAYOUT});
    });

    test('a symlinked gtk.css (a relative chain) is edited at its target and stays a link', () => {
        const io = new FakeIo();
        io.putLink(`${CONFIG}/gtk-4.0/gtk.css`, '../dots/a.css');
        io.putLink(`${CONFIG}/dots/a.css`, '/dots/real.css');
        io.putFile('/dots/real.css', 'a {}\n');
        assert.deepEqual(apply(io, EXT), {errors: []});
        assert.deepEqual(io.entries.get(`${CONFIG}/gtk-4.0/gtk.css`), {kind: 'symlink', target: '../dots/a.css'});
        assert.equal(io.text('/dots/real.css'), `${L}\na {}\n`);
        assert.deepEqual(stateOf(io).toolkits['gtk-4.0'], {createdCss: false, createdDir: false});
    });

    test('a dangling gtk.css link skips that toolkit only', () => {
        const io = new FakeIo();
        io.putLink(`${CONFIG}/gtk-3.0/gtk.css`, '/gone/gtk.css');
        const outcome = apply(io, EXT);
        assert.equal(outcome.errors.length, 1);
        assert.match(outcome.errors[0], /gtk-3\.0.*does not exist/);
        assert.ok(io.logs.some(l => l.startsWith('[escapefromny] window buttons: gtk-3.0')));
        assert.equal(io.has(`${CONFIG}/gtk-3.0/escapefromny`), false);
        assert.equal(io.has('/gone/gtk.css'), false);
        assert.equal(io.text(`${CONFIG}/gtk-4.0/gtk.css`), L + '\n');
        const state = stateOf(io);
        assert.deepEqual(Object.keys(state.toolkits), ['gtk-4.0']);
        assert.deepEqual(state.flatpak!.added, [G4]);
        assert.equal(io.layout, OUR_LAYOUT);
    });

    test('a gtk.css that is a directory, or a gtk-N.0 that is a file, skips that toolkit', () => {
        const io = new FakeIo();
        io.mkdirs(`${CONFIG}/gtk-4.0/gtk.css`);
        io.putFile(`${CONFIG}/gtk-3.0`, 'x');
        assert.equal(apply(io, EXT).errors.length, 2);
        assert.equal(io.has(STATE_PATH), false);
    });

    test('with no toolkit given our stylesheet, the layout and Flatpak are left alone', () => {
        const io = new FakeIo();
        for (const name of SHIPPED_FILES['gtk-3.0']) io.entries.delete(`${EXT}/window-buttons/gtk-3.0/${name}`);
        for (const name of SHIPPED_FILES['gtk-4.0']) io.entries.delete(`${EXT}/window-buttons/gtk-4.0/${name}`);
        assert.equal(apply(io, EXT).errors.length, 2);
        assert.equal(io.layout, DEFAULT_LAYOUT);
        assert.deepEqual(io.layoutWrites, []);
        assert.equal(io.has(OVERRIDES), false);
        assert.ok(io.logs.some(l => l.includes('no toolkit has our stylesheet; leaving button-layout alone')));
        // Nothing created and nothing recorded: no residue for a missing extension to leave behind.
        assert.equal(io.has(STATE_PATH), false);
        assert.equal(io.has(`${CONFIG}/gtk-3.0`), false);
        assert.equal(io.has(`${CONFIG}/gtk-4.0`), false);
    });

    test('with one toolkit given our stylesheet, the layout is set', () => {
        const io = new FakeIo();
        io.putFile(`${CONFIG}/gtk-3.0`, 'x');
        assert.equal(apply(io, EXT).errors.length, 1);
        assert.equal(io.layout, OUR_LAYOUT);
    });

    test('without flatpak: the overrides are untouched, nothing recorded, noted once', () => {
        resetNotes();
        const io = new FakeIo();
        io.flatpak = false;
        assert.deepEqual(apply(io, EXT), {errors: []});
        apply(io, EXT);
        assert.equal(io.has(`${CONFIG}/../.local/share/flatpak`), false);
        assert.equal(io.has(OVERRIDES), false);
        assert.equal(stateOf(io).flatpak, null);
        assert.equal(io.logs.filter(l => l.includes('flatpak is not installed')).length, 1);
    });

    test('Flatpak overrides that already grant access are left alone', () => {
        const io = new FakeIo();
        io.putFile(OVERRIDES, '[Context]\nfilesystems=xdg-config/gtk-3.0;xdg-config/gtk-4.0:rw;\n');
        apply(io, EXT);
        assert.equal(io.text(OVERRIDES), '[Context]\nfilesystems=xdg-config/gtk-3.0;xdg-config/gtk-4.0:rw;\n');
        assert.equal(stateOf(io).flatpak, null);
    });

    test('a home grant does not reach GTK in the sandbox: ours are added', () => {
        const io = new FakeIo();
        io.putFile(OVERRIDES, '[Context]\nfilesystems=home;\n');
        apply(io, EXT);
        assert.equal(io.text(OVERRIDES), `[Context]\nfilesystems=home;${G3};${G4};\n`);
        assert.deepEqual(stateOf(io).flatpak!.added, [G3, G4]);
    });

    test('a denied toolkit is noted and not granted', () => {
        const io = new FakeIo();
        io.putFile(OVERRIDES, '[Context]\nfilesystems=!xdg-config/gtk-4.0;\n');
        apply(io, EXT);
        assert.equal(io.text(OVERRIDES), `[Context]\nfilesystems=!xdg-config/gtk-4.0;${G3};\n`);
        assert.ok(io.logs.some(l => l.includes('deny gtk-4.0')));
    });

    test('a failing copy keeps that toolkit out of the import and Flatpak but records the dir it made', () => {
        const io = new FakeIo();
        io.failures.add(`copy ${CONFIG}/gtk-4.0/escapefromny/zoom.svg`);
        const outcome = apply(io, EXT);
        assert.equal(outcome.errors.length, 1);
        assert.equal(io.has(`${CONFIG}/gtk-4.0/gtk.css`), false);
        assert.deepEqual(stateOf(io).toolkits['gtk-4.0'], {createdCss: false, createdDir: true});
        assert.deepEqual(stateOf(io).flatpak!.added, [G3]);
    });

    test('a failing layout write records no layout; the rest is recorded', () => {
        const io = new FakeIo();
        io.failures.add('setLayout');
        assert.equal(apply(io, EXT).errors.length, 1);
        assert.equal(stateOf(io).layout, null);
        assert.equal(Object.keys(stateOf(io).toolkits).length, 2);
    });

    test('an unreadable layout is an error, not a throw', () => {
        const io = new FakeIo();
        io.failures.add('getLayout');
        assert.equal(apply(io, EXT).errors.length, 1);
        assert.equal(stateOf(io).layout, null);
    });

    test('a failing Flatpak write records no Flatpak entries', () => {
        const io = new FakeIo();
        io.putFile(OVERRIDES, '[Context]\nfilesystems=a;\n');
        io.failures.add(`write ${OVERRIDES}`);
        assert.equal(apply(io, EXT).errors.length, 1);
        assert.equal(stateOf(io).flatpak, null);
        assert.equal(io.text(OVERRIDES), '[Context]\nfilesystems=a;\n');
    });

    test('a failing Flatpak write keeps the directories it created in the record', () => {
        const io = new FakeIo();
        io.failures.add(`write ${OVERRIDES}`);
        assert.equal(apply(io, EXT).errors.length, 1);
        assert.deepEqual(stateOf(io).flatpak, {
            added: [], createdFile: false, createdGroup: false, createdKey: false,
            createdDirs: [`${DATA}/flatpak/overrides`, `${DATA}/flatpak`],
        });
    });

    test('a missing shipped file is an error for that toolkit', () => {
        const io = new FakeIo();
        io.entries.delete(`${EXT}/window-buttons/gtk-3.0/close.svg`);
        assert.equal(apply(io, EXT).errors.length, 1);
        assert.equal(io.has(`${CONFIG}/gtk-3.0/gtk.css`), false);
    });

    test('the state is not rewritten when nothing changed', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.ops = [];
        apply(io, EXT);
        assert.ok(!io.ops.includes(`write ${STATE_PATH}`));
    });

    test('a gtk.css the user deleted while we were on is created again and marked ours', () => {
        const io = new FakeIo();
        io.putFile(`${CONFIG}/gtk-4.0/gtk.css`, 'a {}\n');
        apply(io, EXT);
        io.entries.delete(`${CONFIG}/gtk-4.0/gtk.css`);
        apply(io, EXT);
        assert.equal(io.text(`${CONFIG}/gtk-4.0/gtk.css`), L + '\n');
        assert.deepEqual(stateOf(io).toolkits['gtk-4.0'], {createdCss: true, createdDir: false});
    });
});
