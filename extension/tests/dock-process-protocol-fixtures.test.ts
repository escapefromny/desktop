// Every case of crates/dock/protocol-fixtures.jsonl, as the Rust end's tests
// check them too (DPR-4), and the version both ends must carry (D2-5).

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

import {HOST_TYPES} from '../src/dock/protocol-host.js';
import {PROGRAM_TYPES} from '../src/dock/protocol-program.js';
import {
    MAX_DEPTH, MAX_LINE_BYTES, PROGRAM_EXIT_PROTOCOL, PROTOCOL_VERSION, REJECT_CLASSES, type Json,
} from '../src/dock/protocol.js';
import {cases, header, reencode, same} from './dock-process-protocol-support.js';

describe('dock protocol: one version and one set of caps', () => {
    test('the fixtures header is this end', () => {
        const h = header();
        assert.equal(h.version, PROTOCOL_VERSION);
        assert.equal(h.maxLineBytes, MAX_LINE_BYTES);
        assert.equal(h.maxDepth, MAX_DEPTH);
        assert.equal(h.exitProtocol, PROGRAM_EXIT_PROTOCOL);
    });

    test('the Rust end carries the same constants', () => {
        const rust = readFileSync('../crates/dock/src/protocol/mod.rs', 'utf8');
        const constant = (name: string): number => {
            const m = rust.match(new RegExp(`^pub const ${name}: \\w+ = ([^;]+);$`, 'm'));
            assert.ok(m, `mod.rs has ${name}`);
            return m[1].replaceAll('_', '').split('*').reduce((n, x) => n * Number(x.trim()), 1);
        };
        assert.equal(constant('VERSION'), PROTOCOL_VERSION);
        assert.equal(constant('MAX_LINE_BYTES'), MAX_LINE_BYTES);
        assert.equal(constant('MAX_DEPTH'), MAX_DEPTH);
        assert.equal(constant('EXIT_PROTOCOL'), PROGRAM_EXIT_PROTOCOL);
    });

    test('the description names the same version and caps', () => {
        const doc = readFileSync('../crates/dock/PROTOCOL.md', 'utf8');
        assert.ok(doc.includes(`The protocol version is **${PROTOCOL_VERSION}**.`));
        assert.ok(doc.includes(`**${MAX_LINE_BYTES}** bytes`));
        assert.ok(doc.includes(`**${MAX_DEPTH}** deep`));
    });
});

describe('dock protocol: the shared fixtures', () => {
    test('every good line decodes and encodes to the same JSON', () => {
        for (const c of cases().filter(c => c.expect === 'ok')) {
            const r = reencode(c.from, c.bytes);
            assert.ok(r.ok, `case ${c.number}: ${JSON.stringify(r)}`);
            const want = JSON.parse(c.canonical ?? new TextDecoder().decode(c.bytes)) as Json;
            const got = JSON.parse(r.line) as Json;
            assert.ok(same(got, want), `case ${c.number}: encoded ${r.line}`);
        }
    });

    test('every bad line is rejected for its reason, at its field', () => {
        for (const c of cases().filter(c => c.expect !== 'ok')) {
            assert.ok((REJECT_CLASSES as readonly string[]).includes(c.expect), `case ${c.number}: ${c.expect}`);
            const r = reencode(c.from, c.bytes);
            assert.ok(!r.ok, `case ${c.number} decoded`);
            assert.equal(r.error.reject, c.expect, `case ${c.number}: ${JSON.stringify(r.error)}`);
            assert.equal(r.error.at, c.at, `case ${c.number}: ${JSON.stringify(r.error)}`);
            assert.equal(r.error.at !== null, c.expect === 'bad-field', `case ${c.number}: only a bad field has a path`);
        }
    });

    test('every message of each direction has a good line', () => {
        const types = (from: string) => new Set(cases()
            .filter(c => c.from === from && c.expect === 'ok' && c.canonical === null)
            .map(c => (JSON.parse(new TextDecoder().decode(c.bytes)) as {type: string}).type));
        assert.deepEqual(types('host'), new Set(HOST_TYPES));
        assert.deepEqual(types('program'), new Set(PROGRAM_TYPES));
    });

    test('every class has a bad line in each direction', () => {
        for (const from of ['host', 'program']) {
            const seen = new Set(cases().filter(c => c.from === from && c.expect !== 'ok').map(c => c.expect));
            assert.deepEqual(seen, new Set(REJECT_CLASSES), from);
        }
    });
});
