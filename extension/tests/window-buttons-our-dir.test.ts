import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {apply} from '../src/window-buttons/apply.js';
import {IMPORT_LINE} from '../src/window-buttons/gtk-css.js';
import {OUR_LAYOUT} from '../src/window-buttons/layout.js';
import {remove} from '../src/window-buttons/remove.js';
import {SHIPPED_FILES} from '../src/window-buttons/shipped.js';
import {parseState} from '../src/window-buttons/state.js';
import {CONFIG, DEFAULT_LAYOUT, EXT, FakeIo, OVERRIDES, STATE_PATH} from './window-buttons-fakes.js';

const L = IMPORT_LINE;
const G3 = 'xdg-config/gtk-3.0:ro';
const OURS4 = `${CONFIG}/gtk-4.0/escapefromny`;
const CSS4 = `${CONFIG}/gtk-4.0/gtk.css`;
const DOTS = '/dots/efny4';

/** What can stand where our `escapefromny/` dir goes without being a real directory. */
const NOT_A_DIR: [string, (io: FakeIo) => void][] = [
    ['a symlink to a directory', io => {
        io.mkdirs(DOTS);
        io.putLink(OURS4, DOTS);
    }],
    ['a dangling symlink', io => io.putLink(OURS4, '/gone')],
    ['a regular file', io => io.putFile(OURS4, 'mine')],
];

/** Every entry under `prefix`, for comparing a subtree before and after. */
function under(io: FakeIo, prefix: string): string {
    return JSON.stringify([...io.entries].filter(([p]) => p === prefix || p.startsWith(prefix + '/')).sort());
}

function toolkitsOf(io: FakeIo): string[] {
    return Object.keys(parseState(io.text(STATE_PATH)).state.toolkits);
}

describe('our escapefromny dir is not a real directory: apply', () => {
    for (const [what, setup] of NOT_A_DIR) {
        test(`${what}: that toolkit is an error and gets nothing; the other one, Flatpak and the layout apply`, () => {
            const io = new FakeIo();
            setup(io);
            const ours = io.entries.get(OURS4);
            const dots = under(io, DOTS);
            const outcome = apply(io, EXT);
            assert.equal(outcome.errors.length, 1);
            assert.match(outcome.errors[0], /^gtk-4\.0: skipped: .*escapefromny is a (symlink|file), not a directory/);
            assert.deepEqual(io.entries.get(OURS4), ours);
            assert.equal(under(io, DOTS), dots);
            assert.equal(io.has(CSS4), false);
            assert.ok(!io.ops.some(op => op.includes('gtk-4.0')), io.ops.join('\n'));
            assert.deepEqual(toolkitsOf(io), ['gtk-3.0']);
            for (const name of SHIPPED_FILES['gtk-3.0']) assert.ok(io.has(`${CONFIG}/gtk-3.0/escapefromny/${name}`));
            assert.equal(io.text(`${CONFIG}/gtk-3.0/gtk.css`), L + '\n');
            assert.equal(io.text(OVERRIDES), `[Context]\nfilesystems=${G3};\n`);
            assert.equal(io.layout, OUR_LAYOUT);
        });
    }

    test('an existing gtk.css keeps its text: no import line goes in', () => {
        const io = new FakeIo();
        io.putFile(CSS4, 'a {}\n');
        io.putLink(OURS4, '/gone');
        assert.match(apply(io, EXT).errors.join('\n'), /^gtk-4\.0: skipped: .*not a directory/);
        assert.equal(io.text(CSS4), 'a {}\n');
    });

    test('both toolkits that way: nothing is installed, no state, the layout stays', () => {
        const io = new FakeIo();
        io.putLink(OURS4, '/gone');
        io.putFile(`${CONFIG}/gtk-3.0/escapefromny`, 'mine');
        const before = io.snapshot();
        assert.equal(apply(io, EXT).errors.length, 2);
        assert.equal(io.snapshot(), before);
        assert.equal(io.layout, DEFAULT_LAYOUT);
    });

    test('turned into a link after an apply: the reconcile writes nothing through it and keeps the record', () => {
        const io = new FakeIo();
        apply(io, EXT);
        for (const name of SHIPPED_FILES['gtk-4.0']) io.entries.delete(`${OURS4}/${name}`);
        io.entries.delete(OURS4);
        io.mkdirs(DOTS);
        io.putLink(OURS4, DOTS);
        const state = io.text(STATE_PATH);
        io.ops = [];
        const outcome = apply(io, EXT);
        assert.equal(outcome.errors.length, 1);
        assert.match(outcome.errors[0], /^gtk-4\.0: skipped: .*escapefromny is a symlink, not a directory/);
        assert.deepEqual(io.ops, []);
        assert.deepEqual(io.listDir(DOTS), []);
        assert.equal(io.text(STATE_PATH), state);
    });
});

describe('our escapefromny dir is not a real directory: remove', () => {
    for (const [what, setup] of NOT_A_DIR) {
        test(`${what}: it and its target stay, noted not an error; the import line still goes`, () => {
            const io = new FakeIo();
            apply(io, EXT);
            for (const name of SHIPPED_FILES['gtk-4.0']) io.entries.delete(`${OURS4}/${name}`);
            io.entries.delete(OURS4);
            setup(io);
            // Our own files where the link points: still not deleted through it.
            if (io.entries.get(DOTS)?.kind === 'dir') {
                for (const name of SHIPPED_FILES['gtk-4.0']) io.putFile(`${DOTS}/${name}`, `gtk-4.0/${name}`);
            }
            const ours = io.entries.get(OURS4);
            const dots = under(io, DOTS);
            assert.deepEqual(remove(io), {errors: []});
            assert.ok(io.logs.some(l => /gtk-4\.0\/escapefromny is a (symlink|file), not a directory; leaving it/.test(l)), io.logs.join('\n'));
            assert.deepEqual(io.entries.get(OURS4), ours);
            assert.equal(under(io, DOTS), dots);
            assert.ok(!io.ops.some(op => op.startsWith('delete') && (op.includes(OURS4) || op.includes(DOTS))));
            // The gtk.css we created held only our line: it goes. The dir stays (the entry is in it).
            assert.equal(io.has(CSS4), false);
            assert.deepEqual(io.listDir(`${CONFIG}/gtk-4.0`), ['escapefromny']);
            assert.equal(io.has(`${CONFIG}/gtk-3.0`), false);
            assert.equal(io.layout, DEFAULT_LAYOUT);
            assert.equal(io.has(STATE_PATH), false);
        });
    }

    test('a gtk.css with the user\'s rules keeps them; only our line goes', () => {
        const io = new FakeIo();
        io.putFile(CSS4, 'a {}\n');
        apply(io, EXT);
        for (const name of SHIPPED_FILES['gtk-4.0']) io.entries.delete(`${OURS4}/${name}`);
        io.entries.delete(OURS4);
        io.putLink(OURS4, '/gone');
        assert.deepEqual(remove(io), {errors: []});
        assert.ok(io.logs.some(l => l.includes('escapefromny is a symlink, not a directory; leaving it and its target alone')));
        assert.equal(io.text(CSS4), 'a {}\n');
    });

    test('a chain of links to a directory is still only noted', () => {
        const io = new FakeIo();
        apply(io, EXT);
        for (const name of SHIPPED_FILES['gtk-4.0']) io.entries.delete(`${OURS4}/${name}`);
        io.entries.delete(OURS4);
        io.mkdirs(DOTS);
        io.putLink('/dots/hop', DOTS);
        io.putLink(OURS4, '/dots/hop');
        assert.deepEqual(remove(io), {errors: []});
        assert.ok(io.logs.some(l => l.includes('escapefromny is a symlink, not a directory; leaving it and its target alone')));
        assert.deepEqual(io.entries.get(OURS4), {kind: 'symlink', target: '/dots/hop'});
        assert.equal(io.entries.get(DOTS)?.kind, 'dir');
    });
});
