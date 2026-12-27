/**
 * A line as far as "a JSON object with a string type": the checks every
 * message shares, in the protocol's order (PROTOCOL.md "Lines"). Pure.
 */

import {MAX_DEPTH, MAX_LINE_BYTES, reject, type Decoded, type Encoded, type Json, type JsonObject} from './protocol.js';

const utf8 = new TextDecoder('utf-8', {fatal: true, ignoreBOM: true});
const encoder = new TextEncoder();

/** A lone surrogate: a string Rust cannot hold. */
const LONE_SURROGATE = /\p{Cs}/u;

/** The deepest nesting of `[` and `{` outside strings; unclosed ones count. */
export function depth(text: string): number {
    let deepest = 0, now = 0, inString = false, escaped = false;
    for (let i = 0; i < text.length; i++) {
        const c = text.charCodeAt(i);
        if (inString) {
            if (escaped) escaped = false;
            else if (c === 0x5c) escaped = true;
            else if (c === 0x22) inString = false;
            continue;
        }
        if (c === 0x22) {
            inString = true;
        } else if (c === 0x5b || c === 0x7b) {
            now++;
            if (now > deepest) deepest = now;
        } else if ((c === 0x5d || c === 0x7d) && now > 0) {
            now--;
        }
    }
    return deepest;
}

export function kindOf(v: Json | undefined): string {
    if (v === null) return 'null';
    if (Array.isArray(v)) return 'an array';
    switch (typeof v) {
    case 'boolean': return 'a boolean';
    case 'number': return 'a number';
    case 'string': return 'a string';
    default: return 'an object';
    }
}

/**
 * What JSON.parse takes but the Rust end refuses: a number out of the
 * double range (parsed here as an infinity) or a lone surrogate, anywhere.
 * The depth check before it bounds the recursion.
 */
function carriable(v: Json): boolean {
    if (typeof v === 'number') return Number.isFinite(v);
    if (typeof v === 'string') return !LONE_SURROGATE.test(v);
    if (v === null || typeof v === 'boolean') return true;
    if (Array.isArray(v)) return v.every(carriable);
    return Object.entries(v as JsonObject).every(([k, x]) => !LONE_SURROGATE.test(k) && carriable(x));
}

/** The byte length and text of a line given as bytes (read) or a string (made here). */
function textOf(line: Uint8Array | string): string {
    if (typeof line === 'string') {
        const bytes = encoder.encode(line).length;
        if (bytes > MAX_LINE_BYTES) reject('too-long', `${bytes} bytes, more than ${MAX_LINE_BYTES}`);
        return line;
    }
    if (line.length > MAX_LINE_BYTES) reject('too-long', `${line.length} bytes, more than ${MAX_LINE_BYTES}`);
    try {
        return utf8.decode(line);
    } catch {
        return reject('not-utf8', 'invalid UTF-8');
    }
}

/** The object a line holds. Throws a `Rejection` (decoders catch it). */
export function parseLine(line: Uint8Array | string): JsonObject {
    const text = textOf(line);
    const deep = depth(text);
    if (deep > MAX_DEPTH) reject('too-deep', `nested ${deep} deep, more than ${MAX_DEPTH}`);
    let value: Json;
    try {
        value = JSON.parse(text) as Json;
    } catch (e) {
        return reject('bad-json', e instanceof Error ? e.message : String(e));
    }
    if (!carriable(value)) reject('bad-json', 'a number out of range or a lone surrogate');
    if (value === null || typeof value !== 'object' || Array.isArray(value)) reject('not-object', `got ${kindOf(value)}`);
    return value as JsonObject;
}

/** The message's `type`. */
export function messageType(map: JsonObject): string {
    const t = Object.hasOwn(map, 'type') ? map.type : undefined;
    if (typeof t === 'string') return t;
    return reject('no-type', t === undefined ? 'no type' : `type is ${kindOf(t)}`);
}

/** How much of an unknown `type` a rejection names, in bytes (PROTOCOL.md "Lines"; the program's TYPE_SHOWN). */
export const TYPE_SHOWN_BYTES = 64;

/**
 * `text` quoted for a log line, cut to its first `max` UTF-8 bytes on a
 * character boundary and marked `…` when it was longer: as the program's
 * `log::shown_to`. `text` may be the other end's, up to a line long.
 */
export function shownTo(text: string, max: number): string {
    let bytes = 0, end = 0;
    while (end < text.length) {
        const c = text.codePointAt(end)!;
        const n = c < 0x80 ? 1 : c < 0x800 ? 2 : c < 0x10000 ? 3 : 4;
        if (bytes + n > max) break;
        bytes += n;
        end += c > 0xffff ? 2 : 1;
    }
    return JSON.stringify(text.slice(0, end)) + (end < text.length ? '…' : '');
}

/** The error for a message `t` that `direction` does not have. `t` is the other end's, of any length: it is cut. */
export function unknownType(t: string, direction: string): never {
    return reject('unknown-type', `${direction} has no message ${shownTo(t, TYPE_SHOWN_BYTES)}`);
}

/** UTF-8 bytes of `text`, for writing and for counting. */
export function bytesOf(text: string): Uint8Array {
    return encoder.encode(text);
}

/**
 * Serializes what `build` makes, then decodes it as the other end would, so
 * nothing is sent that it would reject. Never throws: a value JSON cannot
 * hold (a cycle in a command) is refused as `bad-json`.
 */
export function encodeChecked<T>(build: () => JsonObject, decode: (line: string) => Decoded<T>): Encoded {
    let line: string;
    try {
        line = JSON.stringify(build());
    } catch (e) {
        return {ok: false, error: {reject: 'bad-json', at: null, detail: e instanceof Error ? e.message : String(e)}};
    }
    const back = decode(line);
    return back.ok ? {ok: true, line} : back;
}
