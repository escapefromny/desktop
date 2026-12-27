// A small stand-in for GLib's key-file code behind `Io.readKeyList` and
// `Io.editKeyList`, so apply/remove run in the node tests. It handles the
// plain files those tests use (no escapes) the way GLib does: groups with
// the same name merged, `;`-separated lists with a trailing `;`, comments
// and blank lines kept, `\n` line endings, a blank line before a new
// group, and the same "only the header went" check as the real layer
// (src/window-buttons/keyfile-group.ts) when a group is dropped (a comment
// above a group stays with the lines before it, as in GLib). The real GLib
// behaviour, escapes and all, is tested under gjs
// (tests/gjs/window-buttons-keyfile.js).

import type {KeyListEdit, KeyListView} from '../src/window-buttons/io.js';
import {onlyHeaderGone} from '../src/window-buttons/keyfile-group.js';

/** A group's lines: `[key, value]` pairs, or a comment or blank line as a string. */
type Group = {name: string | null; lines: (string | [string, string])[]};

function parse(text: string): Group[] {
    const groups: Group[] = [{name: null, lines: []}];
    let at = groups[0];
    const lines = text.split(/\r?\n/);
    if (lines[lines.length - 1] === '') lines.pop();
    for (const line of lines) {
        const t = line.trim();
        const header = /^\[([^\]]+)\]$/.exec(t);
        if (header) {
            // A repeated group is merged into the first one.
            at = groups.find(g => g.name === header[1]) ?? {name: header[1], lines: []};
            if (!groups.includes(at)) groups.push(at);
        } else if (t === '' || t.startsWith('#')) {
            at.lines.push(line);
        } else if (t.includes('=') && at.name !== null && !t.endsWith('\\')) {
            const eq = line.indexOf('=');
            at.lines.push([line.slice(0, eq).trim(), line.slice(eq + 1).trim()]);
        } else {
            throw new Error(`Key file contains line “${line}” which is not a key-value pair, group, or comment`);
        }
    }
    return groups;
}

function serialize(groups: Group[]): string {
    return groups.map(g => [
        ...(g.name === null ? [] : [`[${g.name}]`]),
        ...g.lines.map(l => (typeof l === 'string' ? l : `${l[0]}=${l[1]}`)),
    ].map(l => l + '\n').join('')).join('');
}

const pairOf = (g: Group | undefined, key: string) =>
    g?.lines.filter((l): l is [string, string] => typeof l !== 'string' && l[0] === key).pop();

function splitList(value: string): string[] {
    const items = value.split(';');
    if (items[items.length - 1] === '') items.pop();
    return items;
}

export function readKeyList(text: string, group: string, key: string): KeyListView {
    const g = parse(text).find(x => x.name === group);
    const pair = pairOf(g, key);
    return {hasGroup: g !== undefined, list: pair ? splitList(pair[1]) : null};
}

export function editKeyList(text: string | null, group: string, key: string, edit: KeyListEdit): string {
    const groups = parse(text ?? '');
    let g = groups.find(x => x.name === group);
    const pair = pairOf(g, key);
    if (edit.list !== null) {
        const value = edit.list.map(i => i + ';').join('');
        if (pair) {
            pair[1] = value;
        } else {
            if (!g) {
                const last = groups[groups.length - 1];
                if (groups.length > 1 && last.lines[last.lines.length - 1] !== '') last.lines.push('');
                g = {name: group, lines: []};
                groups.push(g);
            }
            // After the group's last key, before its trailing comments and blank lines.
            let at = g.lines.length;
            while (at > 0 && typeof g.lines[at - 1] === 'string') at--;
            g.lines.splice(at, 0, [key, value]);
        }
    } else if (g && pair) {
        g.lines.splice(g.lines.indexOf(pair), 1);
    }
    const out = serialize(groups);
    if (!edit.dropEmptyGroup || !g || g.lines.some(l => typeof l !== 'string')) return out;
    // The group goes only if that takes out nothing but its header (and blank lines), as with GLib.
    const rest = serialize(groups.filter(x => x !== g));
    return onlyHeaderGone(out, rest, group) ? rest : out;
}
