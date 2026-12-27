// The state record on failure paths: every change outside our own files is
// recorded before it is made, and an unreadable record is moved aside.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {apply} from '../src/window-buttons/apply.js';
import {IMPORT_LINE} from '../src/window-buttons/gtk-css.js';
import {hasState} from '../src/window-buttons/io.js';
import {OUR_LAYOUT} from '../src/window-buttons/layout.js';
import {start} from '../src/window-buttons/lifecycle.js';
import {remove} from '../src/window-buttons/remove.js';
import {parseState, type State} from '../src/window-buttons/state.js';
import {CONFIG, DEFAULT_LAYOUT, EXT, FakeIo, FakeSettings, OVERRIDES, STATE_PATH} from './window-buttons-fakes.js';

const G3 = 'xdg-config/gtk-3.0:ro';
const G4 = 'xdg-config/gtk-4.0:ro';
const CSS3 = `${CONFIG}/gtk-3.0/gtk.css`;
const CSS4 = `${CONFIG}/gtk-4.0/gtk.css`;
const CORRUPT = `${STATE_PATH}.corrupt`;

function stateOf(io: FakeIo): State {
    const loaded = parseState(io.text(STATE_PATH));
    assert.equal(loaded.status, 'ok');
    return loaded.state;
}

/** Both gtk.css files there already (empty), so apply creates nothing it has to record first. */
function withCss(io: FakeIo): FakeIo {
    io.putFile(CSS3, '');
    io.putFile(CSS4, '');
    return io;
}

/** Fails the `n`-th write of the state file (1-based) and only that one. */
class FailNthStateWrite extends FakeIo {
    writes = 0;
    constructor(readonly n: number) {
        super();
    }
    writeText(path: string, text: string): void {
        if (path === STATE_PATH && ++this.writes === this.n) throw new Error('disk full');
        super.writeText(path, text);
    }
}

describe('changes outside our files are recorded first', () => {
    test('the layout record is on disk before the layout is set', () => {
        const io = new FakeIo();
        let onDisk: string | null = null;
        const set = io.setLayout.bind(io);
        io.setLayout = value => {
            onDisk = io.text(STATE_PATH);
            set(value);
        };
        apply(io, EXT);
        assert.deepEqual(parseState(onDisk).state.layout, {saved: DEFAULT_LAYOUT, set: OUR_LAYOUT, pending: true});
    });

    test('the Flatpak record is on disk before the overrides are written', () => {
        const io = new FakeIo();
        let onDisk: string | null = null;
        const write = io.writeText.bind(io);
        io.writeText = (path, text) => {
            if (path === OVERRIDES) onDisk = io.text(STATE_PATH);
            write(path, text);
        };
        apply(io, EXT);
        // Recorded as this run's pending part; nothing earlier is confirmed.
        const flatpak = parseState(onDisk).state.flatpak!;
        assert.deepEqual([flatpak.pending?.added, flatpak.pending?.createdFile, flatpak.added], [[G3, G4], true, []]);
    });

    test('a state that cannot be written: the layout and overrides are not changed', () => {
        const io = withCss(new FakeIo());
        io.failures.add(`write ${STATE_PATH}`);
        const outcome = apply(io, EXT);
        assert.deepEqual(outcome.errors.map(e => e.replace(/:.*/, '')), ['flatpak overrides', 'button-layout', 'writing the state']);
        assert.equal(io.layout, DEFAULT_LAYOUT);
        assert.deepEqual(io.layoutWrites, []);
        assert.equal(io.has(OVERRIDES), false);
        assert.equal(io.text(CSS4), IMPORT_LINE + '\n');
        assert.ok(io.logs.some(l => l.includes('button-layout: not changed, because the change could not be recorded')));
        assert.ok(io.logs.some(l => l.includes('flatpak overrides: not changed, because the change could not be recorded')));
    });

    test('after a first apply that could not record, a later apply and remove give the user their layout back', () => {
        const io = new FakeIo();
        io.failures.add(`write ${STATE_PATH}`);
        apply(io, EXT);
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.layout, DEFAULT_LAYOUT);
        assert.equal(io.has(OVERRIDES), false);
        io.failures.clear();
        assert.deepEqual(apply(io, EXT), {errors: []});
        assert.deepEqual(stateOf(io).layout, {saved: DEFAULT_LAYOUT, set: OUR_LAYOUT});
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.layout, DEFAULT_LAYOUT);
        assert.equal(io.has(OVERRIDES), false);
    });

    test('only the layout record failing: Flatpak done and recorded, the layout untouched', () => {
        // The first write records the gtk dirs and gtk.css apply creates.
        const io = new FailNthStateWrite(3);
        assert.equal(apply(io, EXT).errors.length, 1);
        assert.equal(io.layout, DEFAULT_LAYOUT);
        assert.equal(stateOf(io).layout, null);
        assert.deepEqual(stateOf(io).flatpak!.added, [G3, G4]);
        remove(io);
        assert.equal(io.has(OVERRIDES), false);
    });

    test('only the Flatpak record failing: the layout done and recorded, the overrides untouched', () => {
        const io = new FailNthStateWrite(2);
        assert.equal(apply(io, EXT).errors.length, 1);
        assert.equal(io.has(OVERRIDES), false);
        assert.equal(stateOf(io).flatpak, null);
        assert.equal(io.layout, OUR_LAYOUT);
        remove(io);
        assert.equal(io.layout, DEFAULT_LAYOUT);
    });

    test('a failed layout write whose record cannot be taken back: remove still leaves the user\'s layout', () => {
        const io = new FailNthStateWrite(4);
        io.failures.add('setLayout');
        assert.equal(apply(io, EXT).errors.length, 2);
        assert.deepEqual(stateOf(io).layout, {saved: DEFAULT_LAYOUT, set: OUR_LAYOUT, pending: true});
        io.failures.clear();
        io.layout = ':close';
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.layout, ':close');
    });
});

describe('an unreadable state is moved aside', () => {
    test('corrupt state plus a dangling gtk.css: the apply is recorded afresh and remove undoes it', () => {
        const io = new FakeIo();
        io.putFile(STATE_PATH, '{garbage');
        io.putLink(CSS3, '/gone/gtk.css');
        assert.equal(apply(io, EXT).errors.length, 1);
        assert.equal(io.text(CORRUPT), '{garbage');
        assert.deepEqual(stateOf(io).flatpak!.added, [G4]);
        assert.equal(io.layout, OUR_LAYOUT);
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.layout, DEFAULT_LAYOUT);
        assert.equal(io.has(OVERRIDES), false);
        assert.equal(io.has(STATE_PATH), false);
        assert.equal(io.text(CORRUPT), '{garbage');
    });

    test('an older .corrupt is replaced', () => {
        const io = new FakeIo();
        io.putFile(CORRUPT, 'old');
        io.putFile(STATE_PATH, 'new garbage');
        apply(io, EXT);
        assert.equal(io.text(CORRUPT), 'new garbage');
    });

    test('a corrupt state that cannot be moved aside is kept, and nothing outside our files changes', () => {
        const io = withCss(new FakeIo());
        io.putFile(STATE_PATH, '{garbage');
        io.failures.add('move');
        const outcome = apply(io, EXT);
        assert.equal(outcome.errors.length, 1);
        assert.match(outcome.errors[0], /^moving the unreadable state \(not JSON/);
        assert.equal(io.text(STATE_PATH), '{garbage');
        assert.equal(io.layout, DEFAULT_LAYOUT);
        assert.equal(io.has(OVERRIDES), false);
        assert.equal(io.text(CSS4), IMPORT_LINE + '\n');
    });

    test('remove with a corrupt state moves it aside, so it runs once', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.putFile(STATE_PATH, '{garbage');
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(hasState(io), false);
        assert.equal(io.text(CORRUPT), '{garbage');
    });

    test('remove with a corrupt state that cannot be moved: an error, the state kept for a rerun', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.putFile(STATE_PATH, '{garbage');
        io.failures.add('move');
        assert.equal(remove(io).errors.length, 1);
        assert.equal(io.text(STATE_PATH), '{garbage');
        assert.equal(io.text(CSS4), '');
    });

    test('setting off with a corrupt state: remove runs on the first enable only', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.putFile(STATE_PATH, '{garbage');
        const settings = new FakeSettings();
        settings.values.set('window-buttons-enabled', false);
        for (let i = 0; i < 3; i++) start(settings, () => io, EXT, () => {})();
        assert.equal(io.logs.filter(l => l.includes('turned off while the extension was disabled')).length, 1);
        assert.equal(io.logs.filter(l => l.includes('unreadable state')).length, 1);
    });
});
