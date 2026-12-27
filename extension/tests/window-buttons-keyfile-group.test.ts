// Dropping a [Context] group we created: the line check the GLib layer and
// the node stand-in share, and apply/remove over a file where the user's
// groups sit after or around ours. The real GLib cases are in
// tests/gjs/window-buttons-keyfile.js.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {apply} from '../src/window-buttons/apply.js';
import {onlyHeaderGone} from '../src/window-buttons/keyfile-group.js';
import {remove} from '../src/window-buttons/remove.js';
import {EXT, FakeIo, OVERRIDES} from './window-buttons-fakes.js';

const G3 = 'xdg-config/gtk-3.0:ro';
const G4 = 'xdg-config/gtk-4.0:ro';
const gone = (before: string, after: string) => onlyHeaderGone(before, after, 'Context');

describe('onlyHeaderGone', () => {
    test('the header alone, wherever the group sits', () => {
        assert.equal(gone('[Context]\n', ''), true);
        assert.equal(gone('[Context]\n\n[Environment]\nFOO=1\n', '[Environment]\nFOO=1\n'), true);
        assert.equal(gone('[Context]\n[Environment]\nFOO=1\n', '[Environment]\nFOO=1\n'), true);
        assert.equal(gone('[A]\nx=1\n\n[Context]\n\n[B]\ny=1\n', '[A]\nx=1\n\n[B]\ny=1\n'), true);
        assert.equal(gone('[A]\nx=1\n[Context]\n[B]\ny=1\n', '[A]\nx=1\n[B]\ny=1\n'), true);
        assert.equal(gone('[A]\nx=1\n\n[Context]\n', '[A]\nx=1\n\n'), true);
    });

    test('a group starting like another one (the same first and last characters) is still found', () => {
        assert.equal(gone('[Context]\n\n[Contexts]\nq=1\n', '[Contexts]\nq=1\n'), true);
        assert.equal(gone('[C]\nq=1\n[Context]\n', '[C]\nq=1\n'), true);
    });

    test('a comment or key that would go with it keeps the group', () => {
        assert.equal(gone('[Context]\n# mine\n\n[B]\ny=1\n', '[B]\ny=1\n'), false);
        assert.equal(gone('# above\n[Context]\n\n[B]\ny=1\n', '[B]\ny=1\n'), false);
        assert.equal(gone('[A]\nx=1\n# above\n[Context]\n[B]\ny=1\n', '[A]\nx=1\n[B]\ny=1\n'), false);
        assert.equal(gone('[Context]\nk=v\n[B]\ny=1\n', '[B]\ny=1\n'), false);
    });

    test('another header, or a changed or added line, is not just our header going', () => {
        assert.equal(gone('[Other]\n', ''), false);
        assert.equal(gone('[Context]\n[B]\n', ''), false);
        assert.equal(gone('[Context]\n[B]\ny=1\n', '[B]\ny=2\n'), false);
        assert.equal(gone('[Context]\n', '[B]\n'), false);
        assert.equal(gone('[A]\n[Context]\n', '[A]\n'), true);
        assert.equal(gone('[A]\n[Context]\n', '[A]\nz=1\n'), false);
    });

    test('nothing gone is not the header gone', () => {
        assert.equal(gone('[Context]\n', '[Context]\n'), false);
        assert.equal(gone('', ''), false);
    });
});

describe('remove: a [Context] we created, with the user\'s groups around it', () => {
    function created(after: (ours: string) => string) {
        const io = new FakeIo();
        apply(io, EXT);
        const ours = io.text(OVERRIDES)!;
        assert.equal(ours, `[Context]\nfilesystems=${G3};${G4};\n`);
        io.putFile(OVERRIDES, after(ours));
        assert.deepEqual(remove(io), {errors: []});
        return io.text(OVERRIDES);
    }

    test('a group appended after ours, with or without a blank line: only the user\'s group stays', () => {
        assert.equal(created(o => `${o}\n[Environment]\nFOO=1\n`), '[Environment]\nFOO=1\n');
        assert.equal(created(o => `${o}[Session Bus Policy]\norg.x=talk\n`), '[Session Bus Policy]\norg.x=talk\n');
    });

    test('ours between two of the user\'s groups: theirs stay, ours goes', () => {
        assert.equal(created(o => `[A]\nx=1\n\n${o}\n[B]\ny=1\n`), '[A]\nx=1\n\n[B]\ny=1\n');
    });

    test('a comment above ours stays, and our empty header goes', () => {
        assert.equal(created(o => `[A]\nx=1\n\n# mine\n${o}\n[B]\ny=1\n`), '[A]\nx=1\n\n# mine\n[B]\ny=1\n');
    });

    test('a comment in our group keeps it, even with a group after it', () => {
        assert.equal(created(o => `${o.replace('[Context]\n', '[Context]\n# mine\n')}\n[B]\ny=1\n`), '[Context]\n# mine\n\n[B]\ny=1\n');
    });
});
