// Garbage of every kind: decoding returns a result and never throws, and
// whatever it accepts encodes back to the same message (as the Rust end's
// garbage tests).

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {decodeHost} from '../src/dock/protocol-host.js';
import {decodeProgram} from '../src/dock/protocol-program.js';
import {MAX_LINE_BYTES, type Json, type JsonObject} from '../src/dock/protocol.js';
import {cases, reencode} from './dock-process-protocol-support.js';

/** xorshift32: the same garbage every run. */
function rng(seed: number): (n: number) => number {
    let x = seed >>> 0;
    return n => {
        x ^= x << 13; x >>>= 0;
        x ^= x >>> 17;
        x ^= x << 5; x >>>= 0;
        return x % n;
    };
}

/** Both directions; anything accepted must round-trip (reencode asserts it). */
function survive(bytes: Uint8Array | string): void {
    reencode('host', bytes);
    reencode('program', bytes);
}

const good = () => cases().filter(c => c.expect === 'ok' && c.bytes.length < 10_000);

describe('dock protocol: garbage', () => {
    test('random bytes', () => {
        const next = rng(0x9e3779b9);
        for (let i = 0; i < 20_000; i++) survive(Uint8Array.from({length: next(48)}, () => next(256)));
    });

    test('random JSON tokens', () => {
        const tokens = ['{', '}', '[', ']', ':', ',', '"', '"type"', '"close"', '"tiles"', '"hello"', '"key"', '"version"',
            '"place"', '"gap"', '"kind"', '"app"', '"\\ud800"', '"\\u00e9"', '1', '-1', '0.5', '1e400', '-0', '4294967296',
            'true', 'false', 'null', ' ', '\r', '﻿', '\\', '"\\""', 'NaN'];
        const next = rng(42);
        for (let i = 0; i < 30_000; i++) {
            let line = next(2) === 0 ? '{"type":' : '';
            for (let n = next(24); n > 0; n--) line += tokens[next(tokens.length)];
            survive(line);
        }
    });

    test('every truncation of a good line is rejected', () => {
        for (const c of good()) {
            for (let cut = 0; cut < c.bytes.length; cut++) {
                if (c.bytes.subarray(cut).every(b => b === 0x20 || b === 0x09 || b === 0x0d || b === 0x0a)) continue;
                assert.ok(!reencode(c.from, c.bytes.subarray(0, cut)).ok, `case ${c.number} cut at ${cut}`);
            }
        }
    });

    test('every byte of a good line mutated', () => {
        for (const c of good()) {
            for (let i = 0; i < c.bytes.length; i++) {
                for (const b of [0x22, 0x7b, 0x5d, 0x5c, 0x30, 0x00, 0xff, 0x78]) {
                    const bytes = c.bytes.slice();
                    bytes[i] = b;
                    survive(bytes);
                }
            }
        }
    });

    test('every field of every good line given every wrong type', () => {
        const wrong: Json[] = [null, true, 0, -1, 1.5, 4294967296, '', 'x', [], {}, [1], {kind: 'x'}];
        const paths = (v: Json, at: string, out: string[][]): string[][] => {
            if (v !== null && typeof v === 'object') {
                for (const [k, x] of Object.entries(v)) {
                    const p = [...at === '' ? [] : at.split('\u0000'), k];
                    if (p.join('.') !== 'type') out.push(p);
                    paths(x, p.join('\u0000'), out);
                }
            }
            return out;
        };
        const set = (v: Json, path: string[], to: Json): Json => {
            const copy = JSON.parse(JSON.stringify(v)) as {[k: string]: Json};
            let here: {[k: string]: Json} = copy;
            for (const p of path.slice(0, -1)) here = here[p] as {[k: string]: Json};
            here[path[path.length - 1]] = to;
            return copy;
        };
        const show = (p: string[]) => p.reduce((s, k) => /^\d+$/.test(k) ? `${s}[${k}]` : s === '' ? k : `${s}.${k}`, '');
        for (const c of good().filter(c => c.canonical === null)) {
            const line = JSON.parse(new TextDecoder().decode(c.bytes)) as JsonObject;
            for (const path of paths(line, '', [])) {
                for (const w of wrong) {
                    const r = reencode(c.from, JSON.stringify(set(line, path, w)));
                    if (r.ok) continue;
                    const at = r.error.at ?? '';
                    const p = show(path);
                    assert.equal(r.error.reject, 'bad-field', `case ${c.number} ${p} = ${JSON.stringify(w)}`);
                    assert.ok(p.startsWith(at) || at.startsWith(p), `case ${c.number} ${p} = ${JSON.stringify(w)}: at ${at}`);
                }
            }
        }
    });

    test('huge lines', () => {
        const fill = (n: number, c: string) => new Uint8Array(n).fill(c.charCodeAt(0));
        const reject = (bytes: Uint8Array) => {
            const d = decodeHost(bytes);
            assert.ok(!d.ok);
            return d.error.reject;
        };
        assert.equal(reject(fill(MAX_LINE_BYTES, '[')), 'too-deep');
        assert.equal(reject(fill(MAX_LINE_BYTES + 1, '{')), 'too-long');
        assert.equal(reject(fill(MAX_LINE_BYTES, '1')), 'bad-json', 'a number out of range');
        assert.equal(reject(fill(MAX_LINE_BYTES, ' ')), 'bad-json');
        assert.equal(reject(fill(MAX_LINE_BYTES, '"')), 'bad-json');
        assert.ok(decodeHost(`{"type":"close","x":${'[1,'.repeat(15)}1${']'.repeat(15)}}`).ok);
        const head = '{"type":"click","key":"';
        const key = 'k'.repeat(MAX_LINE_BYTES - head.length - 2);
        const d = decodeProgram(`${head}${key}"}`);
        assert.ok(d.ok && d.message.type === 'click' && d.message.key.length === key.length);
    });
});
