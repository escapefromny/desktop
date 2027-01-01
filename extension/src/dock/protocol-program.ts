/**
 * Program to host: what the user did on the dock, for the host to carry
 * out, and the answers to `hello` and `ping` (PROTOCOL.md "Program to
 * host"). Pure.
 */

import {asStr, Obj} from './protocol-fields.js';
import type {MenuCommand} from './protocol-page.js';
import {encodeChecked, messageType, parseLine, unknownType} from './protocol-text.js';
import {attempt, describeError, PROTOCOL_VERSION, type Decoded, type Encoded, type JsonObject} from './protocol.js';

export type ProgramMessage =
    | {readonly type: 'hello'; readonly version: number}
    | {readonly type: 'click'; readonly key: string}
    /** Paths dropped on a tile whose `files` is true. */
    | {readonly type: 'drop-files'; readonly key: string; readonly files: readonly string[]}
    | {readonly type: 'ask-menu'; readonly key: string}
    /** A picked item's command, as the host sent it in `menu`. */
    | {readonly type: 'command'; readonly key: string; readonly command: MenuCommand}
    | {readonly type: 'open-item'; readonly key: string; readonly id: string}
    | {readonly type: 'enter-folder'; readonly key: string; readonly uri: string; readonly title: string}
    | {readonly type: 'show-folder'; readonly uri: string}
    | {readonly type: 'show-apps'}
    /** A tile was dragged to before `before`, or after the last of those it goes among (null). */
    | {readonly type: 'arrange'; readonly key: string; readonly before: string | null}
    /** A tile was dragged off the dock. */
    | {readonly type: 'remove'; readonly key: string}
    /** Where the dock's background is in its window now. */
    | {readonly type: 'shape'; readonly x: number; readonly y: number; readonly width: number; readonly height: number}
    | {readonly type: 'pong'; readonly id: number};

export type ProgramType = ProgramMessage['type'];

export const PROGRAM_TYPES: readonly ProgramType[] = [
    'hello', 'click', 'drop-files', 'ask-menu', 'command', 'open-item', 'enter-folder', 'show-folder', 'show-apps',
    'arrange', 'remove', 'shape', 'pong',
];

function read(map: JsonObject): ProgramMessage {
    const o = new Obj(map, '');
    const type = messageType(map);
    switch (type) {
    case 'hello': return {type, version: o.uint('version')};
    case 'click': return {type, key: o.key('key')};
    case 'drop-files': return {type, key: o.key('key'), files: o.list('files', asStr)};
    case 'ask-menu': return {type, key: o.key('key')};
    case 'command': return {type, key: o.key('key'), command: o.command('command')};
    case 'open-item': return {type, key: o.key('key'), id: o.key('id')};
    case 'enter-folder': return {type, key: o.key('key'), uri: o.key('uri'), title: o.str('title')};
    case 'show-folder': return {type, uri: o.key('uri')};
    case 'show-apps': return {type};
    case 'arrange': return {type, key: o.key('key'), before: o.nullableKey('before')};
    case 'remove': return {type, key: o.key('key')};
    case 'shape': return {
        type, x: o.number('x', 0, false), y: o.number('y', 0, false), width: o.number('width', 0, false), height: o.number('height', 0, true),
    };
    case 'pong': return {type, id: o.uint('id')};
    default: return unknownType(type, 'program to host');
    }
}

/** Decodes one line from the program (without its `\n`). Never throws. */
export function decodeProgram(line: Uint8Array | string): Decoded<ProgramMessage> {
    return attempt(() => read(parseLine(line)));
}

function fields(m: ProgramMessage): JsonObject {
    switch (m.type) {
    case 'hello': return {version: m.version};
    case 'click':
    case 'remove':
    case 'ask-menu': return {key: m.key};
    case 'arrange': return {key: m.key, before: m.before};
    case 'drop-files': return {key: m.key, files: [...m.files]};
    case 'command': return {key: m.key, command: m.command};
    case 'open-item': return {key: m.key, id: m.id};
    case 'enter-folder': return {key: m.key, uri: m.uri, title: m.title};
    case 'show-folder': return {uri: m.uri};
    case 'show-apps': return {};
    case 'shape': return {x: m.x, y: m.y, width: m.width, height: m.height};
    case 'pong': return {id: m.id};
    }
}

/** The line for `m` without its `\n`, or why the host would reject it. Never throws. */
export function encodeProgram(m: ProgramMessage): Encoded {
    return encodeChecked(() => ({type: m.type, ...fields(m)}), decodeProgram);
}

/** What the program's first line says about it (PROTOCOL.md "Handshake"). */
export type HelloVerdict =
    | {readonly kind: 'matches'}
    /** A `hello` of another version: give up on the program. */
    | {readonly kind: 'mismatch'; readonly version: number}
    /** Anything else: it does not speak this protocol; fall back. */
    | {readonly kind: 'not-hello'; readonly reason: string};

export function helloFromProgram(line: Uint8Array | string): HelloVerdict {
    const d = decodeProgram(line);
    if (!d.ok) return {kind: 'not-hello', reason: `the first line was rejected: ${describeError(d.error)}`};
    if (d.message.type !== 'hello') return {kind: 'not-hello', reason: `the first message was ${d.message.type}, not hello`};
    return d.message.version === PROTOCOL_VERSION ? {kind: 'matches'} : {kind: 'mismatch', version: d.message.version};
}
