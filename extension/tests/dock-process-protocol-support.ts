// The shared protocol fixtures (crates/dock/protocol-fixtures.jsonl, read
// from the extension directory as the tests run there), and comparing JSON
// as JSON. Both ends' tests read the same file (PROTOCOL.md "Fixtures").

import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

import {decodeHost, encodeHost} from '../src/dock/protocol-host.js';
import {decodeProgram, encodeProgram} from '../src/dock/protocol-program.js';
import type {DecodeError, Json, JsonObject} from '../src/dock/protocol.js';

export const FIXTURES = '../crates/dock/protocol-fixtures.jsonl';

export interface Case {
    number: number;
    from: 'host' | 'program';
    expect: string;
    bytes: Uint8Array;
    canonical: string | null;
    at: string | null;
}

export function records(): JsonObject[] {
    return readFileSync(FIXTURES, 'utf8').split('\n').filter(l => l !== '').map(l => JSON.parse(l) as JsonObject);
}

export function header(): JsonObject {
    const h = records().find(r => Object.hasOwn(r, 'header'));
    assert.ok(h, 'the fixtures have a header');
    return h.header as JsonObject;
}

/** `line` or `bytes`, padded with spaces before its last byte to `padTo` bytes. */
function bytesOf(r: JsonObject): Uint8Array {
    let bytes = typeof r.line === 'string' ? new TextEncoder().encode(r.line)
        : new Uint8Array(r.bytes as number[]);
    if (typeof r.padTo === 'number') {
        assert.ok(bytes.length > 0 && bytes.length < r.padTo, 'padTo grows the line');
        const padded = new Uint8Array(r.padTo).fill(0x20);
        padded.set(bytes.subarray(0, bytes.length - 1));
        padded[r.padTo - 1] = bytes[bytes.length - 1];
        bytes = padded;
    }
    return bytes;
}

export function cases(): Case[] {
    const out = records().flatMap((r, i): Case[] => Object.hasOwn(r, 'header') ? [] : [{
        number: i + 1,
        from: r.from as 'host' | 'program',
        expect: r.expect as string,
        bytes: bytesOf(r),
        canonical: typeof r.canonical === 'string' ? r.canonical : null,
        at: typeof r.at === 'string' ? r.at : null,
    }]);
    assert.ok(out.length > 100, 'the fixtures were all read');
    return out;
}

export type Round = {ok: true; line: string} | {ok: false; error: DecodeError};

/** Decodes as sent by `from` and encodes again, checking the new line decodes to the same message. */
export function reencode(from: string, bytes: Uint8Array | string): Round {
    const [decode, encode] = from === 'host'
        ? [decodeHost, (m: unknown) => encodeHost(m as Parameters<typeof encodeHost>[0])] as const
        : [decodeProgram, (m: unknown) => encodeProgram(m as Parameters<typeof encodeProgram>[0])] as const;
    const d = decode(bytes);
    if (!d.ok) return d;
    const e = encode(d.message);
    assert.ok(e.ok, `a decoded message encodes: ${JSON.stringify(e)}`);
    const again = decode(e.line);
    assert.ok(again.ok, e.line);
    assert.deepEqual(again.message, d.message, e.line);
    return {ok: true, line: e.line};
}

/** The same JSON whatever the key order. */
export function same(a: Json, b: Json): boolean {
    if (Array.isArray(a) || Array.isArray(b)) {
        return Array.isArray(a) && Array.isArray(b) && a.length === b.length && a.every((x, i) => same(x, b[i]));
    }
    if (a !== null && b !== null && typeof a === 'object' && typeof b === 'object') {
        const [x, y] = [a as JsonObject, b as JsonObject];
        const keys = Object.keys(x);
        return keys.length === Object.keys(y).length && keys.every(k => Object.hasOwn(y, k) && same(x[k], y[k]));
    }
    return a === b;
}
