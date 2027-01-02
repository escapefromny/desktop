// Messages made in code: what encoding refuses, the handshake verdict,
// error text, and that the extension's own menu entries fit the protocol's.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import type {MenuEntry as ModelEntry} from '../src/dock/menu-model.js';
import {decodeHost, encodeHost, type HostMessage} from '../src/dock/protocol-host.js';
import type {MenuCommand, MenuEntry} from '../src/dock/protocol-page.js';
import {decodeProgram, encodeProgram, helloFromProgram} from '../src/dock/protocol-program.js';
import {depth} from '../src/dock/protocol-text.js';
import {describeError, MAX_LINE_BYTES, PROTOCOL_VERSION, type Encoded} from '../src/dock/protocol.js';

const refused = (e: Encoded) => {
    assert.ok(!e.ok, 'refused');
    return e.error;
};
const screen = (width: number): HostMessage => ({type: 'screen', width, height: 800, scale: 1, work: [0, 0, 1, 1]});

describe('dock protocol: encoding', () => {
    test('refuses what the program would reject', () => {
        for (const w of [NaN, Infinity, -Infinity, 0, -1]) assert.equal(refused(encodeHost(screen(w))).at, 'width', `${w}`);
        const config = (iconSize: number, magnification: number, opacity = 55, gridOpacity = 82): HostMessage => ({
            type: 'config', iconSize, magnification, showIndicators: true, animateOpening: true, opacity, gridOpacity,
        });
        for (const bad of [0, 1, 15, 129, 16.5, -1]) assert.equal(refused(encodeHost(config(bad, 88))).at, 'iconSize', `${bad}`);
        for (const good of [16, 48, 128]) assert.ok(encodeHost(config(good, 88)).ok, `${good}`);
        for (const bad of [1, 15, 129, 16.5, -1]) assert.equal(refused(encodeHost(config(48, bad))).at, 'magnification', `${bad}`);
        for (const bad of [-1, 101, 5.5]) assert.equal(refused(encodeHost(config(48, 88, bad))).at, 'opacity', `${bad}`);
        for (const bad of [-1, 101, 5.5]) assert.equal(refused(encodeHost(config(48, 88, 55, bad))).at, 'gridOpacity', `${bad}`);
        for (const good of [0, 55, 100]) assert.ok(encodeHost(config(48, 88, good)).ok, `${good}`);
        for (const good of [0, 16, 88, 128]) assert.ok(encodeHost(config(48, good)).ok, `${good}`);
        assert.equal(refused(encodeHost({type: 'tiles', tiles: [{kind: 'separator', key: 'a'}, {kind: 'separator', key: ''}]})).at, 'tiles[1].key');
        assert.equal(refused(encodeHost({type: 'launched', key: '\ud800'})).reject, 'bad-json');
        assert.equal(refused(encodeHost({type: 'gap', place: 2 ** 32})).at, 'place');
    });

    test('refuses a line over the cap, and takes one at it', () => {
        assert.equal(refused(encodeHost({type: 'launched', key: 'x'.repeat(MAX_LINE_BYTES)})).reject, 'too-long');
        const key = 'x'.repeat(MAX_LINE_BYTES - '{"type":"launched","key":""}'.length);
        const e = encodeHost({type: 'launched', key});
        assert.ok(e.ok && e.line.length === MAX_LINE_BYTES);
        const multi = 'é'.repeat(MAX_LINE_BYTES / 2);
        assert.equal(refused(encodeHost({type: 'launched', key: multi})).reject, 'too-long', 'bytes, not characters');
    });

    test('a command that JSON cannot hold is refused, not thrown', () => {
        const command: {kind: string; self?: unknown} = {kind: 'quit'};
        command.self = command;
        const r = encodeProgram({type: 'command', key: 'a', command: command as unknown as MenuCommand});
        assert.equal(refused(r).reject, 'bad-json');
    });

    test('drops fields it does not know and fills in menu defaults', () => {
        const m = {type: 'close', extra: 1} as unknown as HostMessage;
        assert.deepEqual(encodeHost(m), {ok: true, line: '{"type":"close"}'});
        const e = encodeHost({type: 'menu', key: 'a', entries: [{kind: 'item', label: 'Quit', command: {kind: 'quit'}}]});
        assert.ok(e.ok);
        assert.deepEqual(JSON.parse(e.line).entries[0], {kind: 'item', label: 'Quit', command: {kind: 'quit'}, checked: false, sensitive: true});
        const p = encodeProgram({type: 'drop-files', key: 'app:a', files: ['', '/a\nb']});
        assert.ok(p.ok && !p.line.includes('\n'));
    });

    test('the extension\'s own menu entries are protocol entries', () => {
        // A compile-time check: menu-model's entries (and their commands) are accepted as they are.
        const model: readonly ModelEntry[] = [
            {kind: 'item', label: 'Window', command: {kind: 'activate-window', window: 3}},
            {kind: 'submenu', label: 'Sort', items: [{kind: 'item', label: 'Name', command: {kind: 'stack-sort', sort: 'name'}, checked: true}]},
        ];
        const entries: readonly MenuEntry[] = model;
        const e = encodeHost({type: 'menu', key: 'stack:a', entries});
        assert.ok(e.ok);
        const d = decodeHost(e.line);
        assert.ok(d.ok && d.message.type === 'menu');
        assert.deepEqual(d.message.entries[0], {kind: 'item', label: 'Window', command: {kind: 'activate-window', window: 3}, checked: false, sensitive: true});
    });
});

describe('dock protocol: the handshake, as the host sees it', () => {
    const hello = (v: unknown) => `{"type":"hello","version":${JSON.stringify(v)}}`;
    test('a hello of this version matches; another version is a mismatch', () => {
        assert.deepEqual(helloFromProgram(hello(PROTOCOL_VERSION)), {kind: 'matches'});
        assert.deepEqual(helloFromProgram(new TextEncoder().encode(hello(PROTOCOL_VERSION))), {kind: 'matches'});
        assert.deepEqual(helloFromProgram(hello(PROTOCOL_VERSION + 1)), {kind: 'mismatch', version: PROTOCOL_VERSION + 1});
        assert.deepEqual(helloFromProgram(hello(0)), {kind: 'mismatch', version: 0});
    });

    test('anything else does not speak the protocol', () => {
        const reason = (line: string) => {
            const v = helloFromProgram(line);
            assert.equal(v.kind, 'not-hello', line);
            return v.kind === 'not-hello' ? v.reason : '';
        };
        assert.match(reason('{"type":"click","key":"a"}'), /click, not hello/);
        assert.match(reason(hello('1')), /bad-field at version/);
        assert.match(reason(''), /bad-json/);
        assert.match(reason('first frame 630ms'), /bad-json/);
        assert.match(reason('{"type":"ping","id":1}'), /unknown-type/);
    });
});

describe('dock protocol: errors and depth', () => {
    test('errors read as the Rust end prints them', () => {
        const d = decodeHost('{"type":"tiles","tiles":[{"kind":"app"}]}');
        assert.ok(!d.ok);
        assert.equal(describeError(d.error), 'bad-field at tiles[0].key: missing');
        const u = decodeProgram('{"type":"tiles"}');
        assert.ok(!u.ok);
        assert.equal(describeError(u.error), 'unknown-type: program to host has no message "tiles"');
        const n = decodeHost('[1]');
        assert.ok(!n.ok);
        assert.equal(describeError(n.error), 'not-object: got an array');
        const t = decodeHost('{"type":3}');
        assert.ok(!t.ok);
        assert.equal(describeError(t.error), 'no-type: type is a number');
    });

    test('depth counts nesting outside strings', () => {
        const cases: [string, number][] = [
            ['', 0], ['1', 0], ['{}', 1], ['[[]]', 2], ['[[],[[]]]', 3], ['{"a":"[[[["}', 1], ['{"a":"\\"[[["}', 1],
            ['{"a":"\\\\"}[[[', 3], [']]]]{', 1], ['[[[[[', 5], ['"unterminated [[[', 0], ['{"a":"\\\\\\"[["}', 1],
        ];
        for (const [text, want] of cases) assert.equal(depth(text), want, text);
    });
});
