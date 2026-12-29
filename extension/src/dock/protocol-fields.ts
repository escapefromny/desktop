/**
 * Reading a message's fields, each failure naming the field's path. Every
 * field is required (a nullable one must be there, as `null`); fields this
 * end does not know are ignored. Mirrors `crates/dock/src/protocol/fields.rs`.
 */

import {reject, type Json, type JsonObject} from './protocol.js';

export function asObj(v: Json, path: string): Obj {
    if (v === null || typeof v !== 'object' || Array.isArray(v)) reject('bad-field', 'expected an object', path);
    return new Obj(v as JsonObject, path);
}

export function asStr(v: Json, path: string): string {
    if (typeof v !== 'string') reject('bad-field', 'expected a string', path);
    return v as string;
}

/** A string that is not empty. */
export function asKey(v: Json, path: string): string {
    if (typeof v !== 'string' || v === '') reject('bad-field', 'expected a string that is not empty', path);
    return v as string;
}

/** A finite number, at least `min`; `open` excludes `min` itself. */
export function asNumber(v: Json, path: string, min: number, open: boolean): number {
    // -0 reads as 0, so a re-encoded message is equal to the first.
    if (typeof v === 'number' && Number.isFinite(v) && (v > min || (!open && v === min))) return v === 0 ? 0 : v;
    return reject('bad-field', `expected a number ${open ? 'more than' : 'at least'} ${min}`, path);
}

/** A whole number in `min..=max`, however written (`7.0` is 7). */
export function asUint(v: Json, path: string, min: number, max: number): number {
    if (typeof v === 'number' && Number.isInteger(v) && v >= min && v <= max) return v === 0 ? 0 : v;
    return reject('bad-field', `expected an integer from ${min} to ${max}`, path);
}

/** No lower bound but finiteness. */
export const ANY = -Number.MAX_VALUE;
export const U32_MAX = 4294967295;

export class Obj {
    constructor(private readonly map: JsonObject, readonly path: string) {}

    /** The path of this object's field `key`. */
    at(key: string): string {
        return this.path === '' ? key : `${this.path}.${key}`;
    }

    private get(key: string): Json {
        if (!Object.hasOwn(this.map, key)) reject('bad-field', 'missing', this.at(key));
        return this.map[key];
    }

    str(key: string): string {
        return asStr(this.get(key), this.at(key));
    }

    /** A string that is not empty. */
    key(key: string): string {
        return asKey(this.get(key), this.at(key));
    }

    nullableKey(key: string): string | null {
        return this.nullable(key, asKey);
    }

    /** `null` is null; anything else goes to `read`. */
    nullable<T>(key: string, read: (v: Json, path: string) => T): T | null {
        const v = this.get(key);
        return v === null ? null : read(v, this.at(key));
    }

    nullableStr(key: string): string | null {
        return this.nullable(key, asStr);
    }

    bool(key: string): boolean {
        const v = this.get(key);
        if (typeof v !== 'boolean') reject('bad-field', 'expected a boolean', this.at(key));
        return v as boolean;
    }

    number(key: string, min: number, open: boolean): number {
        return asNumber(this.get(key), this.at(key), min, open);
    }

    uint(key: string, min = 0, max = U32_MAX): number {
        return asUint(this.get(key), this.at(key), min, max);
    }

    nullableUint(key: string): number | null {
        return this.nullable(key, (v, path) => asUint(v, path, 0, U32_MAX));
    }

    /** One of `names`. */
    choice<T extends string>(key: string, names: readonly T[]): T {
        const v = this.get(key);
        if (typeof v !== 'string' || !(names as readonly string[]).includes(v))
            reject('bad-field', `expected one of: ${names.join(', ')}`, this.at(key));
        return v as T;
    }

    obj(key: string): Obj {
        return asObj(this.get(key), this.at(key));
    }

    /** An object passed on as it is (a menu command), with a string `kind`. */
    command(key: string): JsonObject & {readonly kind: string} {
        const v = this.get(key);
        const ok = v !== null && typeof v === 'object' && !Array.isArray(v) && Object.hasOwn(v, 'kind') &&
            typeof (v as JsonObject).kind === 'string';
        if (!ok) reject('bad-field', 'expected an object with a string kind', this.at(key));
        return v as JsonObject & {readonly kind: string};
    }

    /** An array, each element read by `read` at its own path (`key[i]`). */
    list<T>(key: string, read: (v: Json, path: string) => T): T[] {
        const v = this.get(key);
        if (!Array.isArray(v)) reject('bad-field', 'expected an array', this.at(key));
        return (v as readonly Json[]).map((x, i) => read(x, `${this.at(key)}[${i}]`));
    }
}
