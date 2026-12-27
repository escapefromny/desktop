// What apply creates (a gtk-N.0 dir, a gtk.css) is recorded before it is
// created, so a state save that fails cannot leave anything unrecorded.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {apply} from '../src/window-buttons/apply.js';
import {IMPORT_LINE} from '../src/window-buttons/gtk-css.js';
import {OUR_LAYOUT} from '../src/window-buttons/layout.js';
import {remove} from '../src/window-buttons/remove.js';
import {parseState, type State} from '../src/window-buttons/state.js';
import {CONFIG, DEFAULT_LAYOUT, EXT, FakeIo, STATE_PATH, StateWritesFailAfter} from './window-buttons-fakes.js';

const CSS4 = `${CONFIG}/gtk-4.0/gtk.css`;

function stateOf(io: FakeIo): State {
    const loaded = parseState(io.text(STATE_PATH));
    assert.equal(loaded.status, 'ok');
    return loaded.state;
}

describe('what apply creates is recorded first', () => {
    test('the record of the dirs and gtk.css is on disk before any of them exists', () => {
        const io = new FakeIo();
        let onDisk: string | null | undefined;
        const make = io.makeDir.bind(io);
        io.makeDir = path => {
            if (onDisk === undefined && path.startsWith(CONFIG)) onDisk = io.text(STATE_PATH);
            make(path);
        };
        apply(io, EXT);
        assert.deepEqual(parseState(onDisk ?? null).state.toolkits, {
            'gtk-3.0': {createdCss: true, createdDir: true}, 'gtk-4.0': {createdCss: true, createdDir: true},
        });
    });

    test('that save failing: nothing is created, nothing outside our files changes; a later apply and remove clean up', () => {
        const io = new StateWritesFailAfter(0);
        // The layout is already ours and Flatpak is absent: nothing else would save the record.
        io.layout = OUR_LAYOUT;
        io.flatpak = false;
        const before = io.snapshot();
        const outcome = apply(io, EXT);
        assert.deepEqual(outcome.errors.map(e => e.replace(/:.*/, '')), ['recording the files we create']);
        assert.equal(io.snapshot(), before);
        assert.ok(io.logs.some(l => l.includes('gtk-4.0: not installed, because what it would create could not be recorded')));
        assert.ok(io.logs.some(l => l.includes('no toolkit has our stylesheet; leaving button-layout alone')));
        io.heal();
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.snapshot(), before);
        assert.deepEqual(apply(io, EXT), {errors: []});
        assert.equal(io.text(CSS4), IMPORT_LINE + '\n');
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.snapshot(), before);
    });

    test('the final save failing: everything created is already recorded, so remove leaves nothing behind', () => {
        // Before: this run's only save was the final one, and a failure left an empty gtk.css and the dirs.
        const io = new StateWritesFailAfter(1);
        io.layout = OUR_LAYOUT;
        io.flatpak = false;
        const before = io.snapshot();
        assert.deepEqual(apply(io, EXT).errors.map(e => e.replace(/:.*/, '')), ['writing the state']);
        assert.equal(io.text(CSS4), IMPORT_LINE + '\n');
        io.heal();
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.snapshot(), before);
    });

    test('a toolkit that creates nothing is installed even when the save fails', () => {
        const io = new StateWritesFailAfter(0);
        io.putFile(CSS4, 'a {}\n');
        io.layout = OUR_LAYOUT;
        io.flatpak = false;
        apply(io, EXT);
        assert.equal(io.text(CSS4), `${IMPORT_LINE}\na {}\n`);
        assert.equal(io.has(`${CONFIG}/gtk-3.0`), false);
    });

    test('a corrupt state that cannot be moved aside: nothing is created', () => {
        const io = new FakeIo();
        io.putFile(STATE_PATH, '{garbage');
        io.failures.add('move');
        apply(io, EXT);
        assert.equal(io.has(`${CONFIG}/gtk-3.0`), false);
        assert.equal(io.has(`${CONFIG}/gtk-4.0`), false);
        assert.equal(io.layout, DEFAULT_LAYOUT);
        assert.equal(io.text(STATE_PATH), '{garbage');
    });

    test('a creation that fails is taken back out of the record', () => {
        const io = new FakeIo();
        io.failures.add(`mkdir ${CONFIG}/gtk-3.0`);
        io.failures.add(`write ${CSS4}`);
        assert.equal(apply(io, EXT).errors.length, 2);
        assert.deepEqual(stateOf(io).toolkits, {
            'gtk-3.0': {createdCss: false, createdDir: false}, 'gtk-4.0': {createdCss: false, createdDir: true},
        });
    });

    test('an earlier record of a creation is kept as it was', () => {
        const io = new FakeIo();
        apply(io, EXT);
        io.entries.delete(CSS4);
        io.failures.add(`write ${CSS4}`);
        apply(io, EXT);
        assert.deepEqual(stateOf(io).toolkits['gtk-4.0'], {createdCss: true, createdDir: true});
    });
});
