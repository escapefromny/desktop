// The Flatpak overrides through apply and remove when GLib's key-file code
// cannot read the file (here the stand-in in window-buttons-fake-keyfile.ts;
// the real GLib cases are in tests/gjs/window-buttons-keyfile.js): the file
// is never changed and the record never lost.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {apply} from '../src/window-buttons/apply.js';
import {IMPORT_LINE} from '../src/window-buttons/gtk-css.js';
import {OUR_LAYOUT} from '../src/window-buttons/layout.js';
import {remove} from '../src/window-buttons/remove.js';
import {parseState, type State} from '../src/window-buttons/state.js';
import {CONFIG, EXT, FakeIo, OVERRIDES, STATE_PATH} from './window-buttons-fakes.js';

const G3 = 'xdg-config/gtk-3.0:ro';
const G4 = 'xdg-config/gtk-4.0:ro';
const CSS4 = `${CONFIG}/gtk-4.0/gtk.css`;

function stateOf(io: FakeIo): State {
    const loaded = parseState(io.text(STATE_PATH));
    assert.equal(loaded.status, 'ok');
    return loaded.state;
}

describe('an overrides file GLib cannot read', () => {
    const BAD = '[Context]\nfilesystems=foo\\\n';

    test('apply: an error, the file left alone, nothing recorded for Flatpak; the rest applied', () => {
        const io = new FakeIo();
        io.putFile(OVERRIDES, BAD);
        const outcome = apply(io, EXT);
        assert.equal(outcome.errors.length, 1);
        assert.match(outcome.errors[0], /^flatpak overrides: /);
        assert.equal(io.text(OVERRIDES), BAD);
        assert.equal(stateOf(io).flatpak, null);
        assert.equal(io.layout, OUR_LAYOUT);
        assert.equal(io.text(CSS4), IMPORT_LINE + '\n');
    });

    test('remove: an error, the file left alone and the record kept; once it reads again, remove finishes', () => {
        const io = new FakeIo();
        apply(io, EXT);
        const broken = `${io.text(OVERRIDES)}oops\n`;
        io.putFile(OVERRIDES, broken);
        const outcome = remove(io);
        assert.equal(outcome.errors.length, 1);
        assert.match(outcome.errors[0], /^flatpak overrides: /);
        assert.equal(io.text(OVERRIDES), broken);
        assert.deepEqual(stateOf(io).flatpak!.added, [G3, G4]);
        io.putFile(OVERRIDES, `[Context]\nfilesystems=${G3};${G4};\n`);
        assert.deepEqual(remove(io), {errors: []});
        assert.equal(io.has(OVERRIDES), false);
    });
});
