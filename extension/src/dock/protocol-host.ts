/**
 * Host to program: what to show, and answers to what the program asked
 * (PROTOCOL.md "Host to program"). Pure.
 */

import {Obj} from './protocol-fields.js';
import {entryJson, pageJson, readEntry, readPage, DISPLAYS, VIEWS, type Display, type MenuEntry, type Page, type View} from './protocol-page.js';
import {encodeChecked, messageType, parseLine, unknownType} from './protocol-text.js';
import {configJson, readConfig, readScreen, readTile, screenJson, tileJson, type Config, type Screen, type Tile} from './protocol-tiles.js';
import {attempt, type Decoded, type Encoded, type JsonObject} from './protocol.js';

export type HostMessage =
    | {readonly type: 'hello'; readonly version: number}
    | ({readonly type: 'config'} & Config)
    | ({readonly type: 'screen'} & Screen)
    | {readonly type: 'tiles'; readonly tiles: readonly Tile[]}
    | {readonly type: 'stack'; readonly view: View; readonly display: Display; readonly page: Page}
    | {readonly type: 'subfolder'; readonly page: Page}
    | {readonly type: 'menu'; readonly key: string; readonly entries: readonly MenuEntry[]}
    /** Make room before that tile for a drag; null closes it. */
    | {readonly type: 'gap'; readonly place: number | null}
    | {readonly type: 'close'}
    | {readonly type: 'launched'; readonly key: string}
    | {readonly type: 'ping'; readonly id: number};

export type HostType = HostMessage['type'];

export const HOST_TYPES: readonly HostType[] = [
    'hello', 'config', 'screen', 'tiles', 'stack', 'subfolder', 'menu', 'gap', 'close', 'launched', 'ping',
];

function read(map: JsonObject): HostMessage {
    const o = new Obj(map, '');
    const type = messageType(map);
    switch (type) {
    case 'hello': return {type, version: o.uint('version')};
    case 'config': return {type, ...readConfig(o)};
    case 'screen': return {type, ...readScreen(o)};
    case 'tiles': return {type, tiles: o.list('tiles', readTile)};
    case 'stack': {
        const view = o.choice('view', VIEWS);
        const display = o.choice('display', DISPLAYS);
        return {type, view, display, page: readPage(o.obj('page'))};
    }
    case 'subfolder': return {type, page: readPage(o.obj('page'))};
    case 'menu': return {type, key: o.key('key'), entries: o.list('entries', readEntry)};
    case 'gap': return {type, place: o.nullableUint('place')};
    case 'close': return {type};
    case 'launched': return {type, key: o.key('key')};
    case 'ping': return {type, id: o.uint('id')};
    default: return unknownType(type, 'host to program');
    }
}

/** Decodes one line from the host (without its `\n`). Never throws. */
export function decodeHost(line: Uint8Array | string): Decoded<HostMessage> {
    return attempt(() => read(parseLine(line)));
}

function fields(m: HostMessage): JsonObject {
    switch (m.type) {
    case 'hello': return {version: m.version};
    case 'config': return configJson(m);
    case 'screen': return screenJson(m);
    case 'tiles': return {tiles: m.tiles.map(tileJson)};
    case 'stack': return {view: m.view, display: m.display, page: pageJson(m.page)};
    case 'subfolder': return {page: pageJson(m.page)};
    case 'menu': return {key: m.key, entries: m.entries.map(entryJson)};
    case 'gap': return {place: m.place};
    case 'close': return {};
    case 'launched': return {key: m.key};
    case 'ping': return {id: m.id};
    }
}

/**
 * The line for `m`, without its `\n`; or, if the program would reject it
 * (a number that is not finite, a value out of range, too long), why not.
 * Never throws.
 */
export function encodeHost(m: HostMessage): Encoded {
    return encodeChecked(() => ({type: m.type, ...fields(m)}), decodeHost);
}
