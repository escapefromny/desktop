/**
 * The dock program's protocol, the host's end: constants, rejection
 * classes and result types. `crates/dock/PROTOCOL.md` is the description;
 * `crates/dock/src/protocol/` is the program's end, and
 * `crates/dock/protocol-fixtures.jsonl` holds the lines both ends' tests
 * decode, re-encode and reject alike.
 *
 * Pure logic: no `gi://` or `resource://` imports, so the Node unit tests
 * load it. The Gio plumbing (pipes, timers, the process) is the host's.
 */

/** Sent in both `hello`s; both ends must speak the same one. */
export const PROTOCOL_VERSION = 2;
/** The longest line either end accepts or writes, in bytes, without its `\n`. */
export const MAX_LINE_BYTES = 4 * 1024 * 1024;
/** The deepest nesting of arrays and objects a line may have (the message is 1). */
export const MAX_DEPTH = 16;
/** The program's exit status when the host's first line is not a `hello` of this version. */
export const PROGRAM_EXIT_PROTOCOL = 3;

/** How long the host waits for the program's `hello` before falling back. */
export const HELLO_TIMEOUT_MS = 10_000;
/** How often the host pings a program, with no ping outstanding. */
export const PING_INTERVAL_MS = 15_000;
/** A ping unanswered this long after it was queued: the program is hung. */
export const PONG_TIMEOUT_MS = 10_000;
/** The most the host queues for a program that is not reading, in bytes. */
export const MAX_QUEUED_BYTES = 16 * 1024 * 1024;
/** Rejected lines from one program after which the host kills it. */
export const MAX_REJECTED_LINES = 100;
/** How much of a rejected line is logged, in bytes. */
export const LOG_EXCERPT_BYTES = 200;

/** Why a line was rejected, in the order the checks run (PROTOCOL.md "Lines"). */
export const REJECT_CLASSES = [
    'too-long', 'not-utf8', 'too-deep', 'bad-json', 'not-object', 'no-type', 'unknown-type', 'bad-field',
] as const;
export type RejectClass = typeof REJECT_CLASSES[number];

export interface DecodeError {
    readonly reject: RejectClass;
    /** The field's path for a `bad-field` (`tiles[2].state`), else null. */
    readonly at: string | null;
    readonly detail: string;
}

export type Decoded<T> = {readonly ok: true; readonly message: T} | {readonly ok: false; readonly error: DecodeError};

/** A line to write, without its `\n`, or why the message was refused. */
export type Encoded = {readonly ok: true; readonly line: string} | {readonly ok: false; readonly error: DecodeError};

export type Json = null | boolean | number | string | readonly Json[] | {readonly [key: string]: Json};
export type JsonObject = {readonly [key: string]: Json};

/** As the Rust end prints it: `bad-field at tiles[0].key: missing`. */
export function describeError(e: DecodeError): string {
    return e.at === null ? `${e.reject}: ${e.detail}` : `${e.reject} at ${e.at}: ${e.detail}`;
}

/** Thrown inside the decoders only; they catch it and return it as a result. */
export class Rejection {
    constructor(readonly error: DecodeError) {}
}

export function reject(reject: RejectClass, detail: string, at: string | null = null): never {
    throw new Rejection({reject, at, detail});
}

/** Runs a decoder, turning its rejection into a result. Nothing else is caught: it would be a bug. */
export function attempt<T>(decode: () => T): Decoded<T> {
    try {
        return {ok: true, message: decode()};
    } catch (e) {
        if (e instanceof Rejection) return {ok: false, error: e.error};
        throw e;
    }
}
