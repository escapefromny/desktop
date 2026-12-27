import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {emptyState, isEmptyState, parseState, serializeState, type State} from '../src/window-buttons/state.js';

const full: State = {
    version: 1,
    toolkits: {'gtk-3.0': {createdCss: true, createdDir: false}, 'gtk-4.0': {createdCss: false, createdDir: true}},
    layout: {saved: 'appmenu:close', set: 'close,minimize,maximize:'},
    flatpak: {
        added: ['xdg-config/gtk-4.0:ro'], createdFile: false, createdGroup: true, createdKey: true,
        createdDirs: ['/home/u/.local/share/flatpak/overrides', '/home/u/.local/share/flatpak'],
    },
    snaps: [],
};

function corruptWith(mutate: (j: Record<string, unknown>) => void): string {
    const j = JSON.parse(serializeState(full)) as Record<string, unknown>;
    mutate(j);
    return JSON.stringify(j);
}

describe('state record', () => {
    test('round-trips through its text', () => {
        assert.deepEqual(parseState(serializeState(full)), {status: 'ok', state: full});
        assert.deepEqual(parseState(serializeState(emptyState())), {status: 'ok', state: emptyState()});
    });

    test('serializes as version 1 JSON ending in a newline', () => {
        const text = serializeState(full);
        assert.equal(JSON.parse(text).version, 1);
        assert.ok(text.endsWith('}\n'));
    });

    test('missing is empty, not corrupt', () => {
        assert.deepEqual(parseState(null), {status: 'missing', state: emptyState()});
    });

    test('empty means nothing recorded', () => {
        assert.equal(isEmptyState(emptyState()), true);
        assert.equal(isEmptyState(full), false);
        assert.equal(isEmptyState({...emptyState(), toolkits: {'gtk-4.0': {createdCss: false, createdDir: false}}}), false);
        assert.equal(isEmptyState({...emptyState(), layout: full.layout}), false);
        assert.equal(isEmptyState({...emptyState(), flatpak: full.flatpak}), false);
        assert.equal(isEmptyState({...emptyState(), snaps: ['x']}), false);
    });

    const corrupt: [string, string][] = [
        ['empty text', ''],
        ['not JSON', '{"version": 1,'],
        ['an array', '[]'],
        ['null', 'null'],
        ['a newer version', corruptWith(j => { j.version = 2; })],
        ['a string version', corruptWith(j => { j.version = '1'; })],
        ['no version', corruptWith(j => { delete j.version; })],
        ['toolkits a list', corruptWith(j => { j.toolkits = []; })],
        ['an unknown toolkit', corruptWith(j => { j.toolkits = {'gtk-2.0': {createdCss: true, createdDir: true}}; })],
        ['a toolkit with a string flag', corruptWith(j => {
            j.toolkits = {'gtk-4.0': {createdCss: 'yes', createdDir: false}};
        })],
        ['a toolkit missing a flag', corruptWith(j => { j.toolkits = {'gtk-4.0': {createdCss: true}}; })],
        ['layout without saved', corruptWith(j => { j.layout = {set: 'x'}; })],
        ['layout a string', corruptWith(j => { j.layout = 'x'; })],
        ['flatpak added not strings', corruptWith(j => { (j.flatpak as Record<string, unknown>).added = [1]; })],
        ['flatpak missing a flag', corruptWith(j => { delete (j.flatpak as Record<string, unknown>).createdKey; })],
        ['no snaps', corruptWith(j => { delete j.snaps; })],
        ['snaps not strings', corruptWith(j => { j.snaps = [null]; })],
        ['flatpak createdDirs not a list', corruptWith(j => { (j.flatpak as Record<string, unknown>).createdDirs = 'x'; })],
        ['flatpak createdDirs relative', corruptWith(j => { (j.flatpak as Record<string, unknown>).createdDirs = ['flatpak']; })],
        ['layout pending a string', corruptWith(j => { (j.layout as Record<string, unknown>).pending = 'yes'; })],
        ['flatpak pending a number', corruptWith(j => { (j.flatpak as Record<string, unknown>).pending = 1; })],
        // The whole-record boolean of an unreleased build: its scope is unknown.
        ['flatpak pending true', corruptWith(j => { (j.flatpak as Record<string, unknown>).pending = true; })],
        ['flatpak pending false', corruptWith(j => { (j.flatpak as Record<string, unknown>).pending = false; })],
        ['flatpak pending missing a flag', corruptWith(j => {
            const f = j.flatpak as Record<string, unknown>;
            f.pending = {...f, createdFile: undefined};
        })],
        ['flatpak pending dirs relative', corruptWith(j => {
            const f = j.flatpak as Record<string, unknown>;
            f.pending = {...f, createdDirs: ['flatpak']};
        })],
        ['flatpak pending inside pending', corruptWith(j => {
            const f = j.flatpak as Record<string, unknown>;
            f.pending = {...f, pending: {...f}};
        })],
    ];
    for (const [what, text] of corrupt) {
        test(`${what} is corrupt and reads as empty`, () => {
            const loaded = parseState(text);
            assert.equal(loaded.status, 'corrupt');
            assert.deepEqual(loaded.state, emptyState());
            assert.ok(loaded.status === 'corrupt' && loaded.reason.length > 0);
        });
    }

    test('a version 1 record from before createdDirs reads as having created no dirs', () => {
        const old = corruptWith(j => { delete (j.flatpak as Record<string, unknown>).createdDirs; });
        const loaded = parseState(old);
        assert.equal(loaded.status, 'ok');
        assert.deepEqual(loaded.state.flatpak, {...full.flatpak, createdDirs: []});
    });

    test('pending round-trips; an older record without it reads exactly as before', () => {
        const newer: State = {
            ...full,
            layout: {...full.layout!, pending: true},
            flatpak: {
                ...full.flatpak!,
                pending: {added: ['xdg-config/gtk-3.0:ro'], createdFile: true, createdGroup: false, createdKey: false, createdDirs: ['/d']},
            },
        };
        assert.deepEqual(parseState(serializeState(newer)), {status: 'ok', state: newer});
        const text = serializeState(full);
        assert.ok(!text.includes('pending'));
        const loaded = parseState(text);
        assert.deepEqual(loaded, {status: 'ok', state: full});
        assert.ok(loaded.status === 'ok' && !('pending' in loaded.state.layout!) && !('pending' in loaded.state.flatpak!));
        const off = corruptWith(j => { (j.layout as Record<string, unknown>).pending = false; });
        assert.deepEqual(parseState(off), {status: 'ok', state: full});
    });

    test('the separator fields of an older record are ignored, whatever they hold, and not written again', () => {
        const old = (extra: Record<string, unknown>) => corruptWith(j => {
            const f = j.flatpak as Record<string, unknown>;
            Object.assign(f, extra);
            f.pending = {...f, pending: undefined};
        });
        const want = {...full, flatpak: {...full.flatpak!, pending: {...full.flatpak!}}};
        for (const extra of [
            {addedSeparator: true, separatorAfter: 'a\\;', padding: '\r\n'},
            {addedSeparator: 'x', separatorAfter: 3, padding: 'x'},
        ]) {
            const loaded = parseState(old(extra));
            assert.deepEqual(loaded, {status: 'ok', state: want}, JSON.stringify(extra));
            const again = serializeState(loaded.state);
            for (const field of ['addedSeparator', 'separatorAfter', 'padding']) assert.ok(!again.includes(field), field);
        }
    });

    test('null layout and flatpak are fine', () => {
        const loaded = parseState(serializeState({...full, layout: null, flatpak: null}));
        assert.equal(loaded.status, 'ok');
    });
});
