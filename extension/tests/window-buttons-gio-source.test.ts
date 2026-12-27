// The Gio layer cannot run under Node; these check the two properties of
// its source that matter for the shell: GSettings writes are not flushed
// on the shell's main loop, and file writes go through GLib's durable
// set-contents.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';
import {readdirSync, readFileSync} from 'node:fs';

const DIR = 'src/window-buttons';
const source = (name: string) => readFileSync(`${DIR}/${name}`, 'utf8');
/** The source without comments, so a mention in a comment does not count. */
const code = (name: string) => source(name).replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '');

describe('window buttons Gio layer', () => {
    test('Gio.Settings.sync() is called only by the reset, after remove', () => {
        const callers = readdirSync(DIR).filter(n => n.endsWith('.ts') && /Settings\.sync\(/.test(code(n)));
        assert.deepEqual(callers, ['reset.ts']);
        const reset = code('reset.ts');
        assert.ok(reset.indexOf('remove(') < reset.indexOf('Gio.Settings.sync()'));
    });

    test('writeText uses g_file_set_contents_full with CONSISTENT and the old mode', () => {
        const gio = code('gio-io.ts');
        assert.match(gio, /GLib\.file_set_contents_full\(path, [^,]+, GLib\.FileSetContentsFlags\.CONSISTENT, mode\)/);
        assert.doesNotMatch(gio, /\.create\(Gio\.FileCreateFlags/);
    });
});
