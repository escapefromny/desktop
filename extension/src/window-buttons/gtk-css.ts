/**
 * The one line the window buttons add to a user's `gtk.css`.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * Apply puts the line first (imports must precede rules); remove takes out
 * exactly that line. Every other byte of the file is kept: other lines,
 * their endings, a BOM, a missing trailing newline.
 */

export const IMPORT_LINE = '@import url("escapefromny/window-buttons.css"); /* escapefromny:window-buttons */';

const BOM = '﻿';

export interface Line {
    text: string;
    /** `\r\n`, `\n`, `\r`, or `''` for a last line without one. */
    eol: string;
}

/** Splits text into lines, each keeping its own line ending. */
export function splitLines(text: string): Line[] {
    const lines: Line[] = [];
    const re = /\r\n|\n|\r/g;
    let start = 0;
    let m: RegExpExecArray | null;
    while ((m = re.exec(text)) !== null) {
        lines.push({text: text.slice(start, m.index), eol: m[0]});
        start = m.index + m[0].length;
    }
    if (start < text.length) lines.push({text: text.slice(start), eol: ''});
    return lines;
}

/** The first line ending in `text`, or `\n` when it has none. */
export function firstEol(text: string): string {
    const m = /\r\n|\n|\r/.exec(text);
    return m ? m[0] : '\n';
}

function stripBom(text: string): {bom: string; body: string} {
    return text.startsWith(BOM) ? {bom: BOM, body: text.slice(1)} : {bom: '', body: text};
}

/** Whether any line of `text` is the import line (ignoring its ending). */
export function hasImport(text: string): boolean {
    return splitLines(stripBom(text).body).some(l => l.text === IMPORT_LINE);
}

export interface Edit {
    text: string;
    changed: boolean;
}

/**
 * Adds the import line as the first line (after a BOM), ended with the
 * file's own line ending. A file that already has the line, anywhere, is
 * returned unchanged. `null` (no file) gives a new file holding the line.
 */
export function insertImport(text: string | null): Edit {
    if (text === null) return {text: IMPORT_LINE + '\n', changed: true};
    if (hasImport(text)) return {text, changed: false};
    const {bom, body} = stripBom(text);
    return {text: bom + IMPORT_LINE + firstEol(body) + body, changed: true};
}

/** Removes every import line together with its line ending; nothing else. */
export function removeImport(text: string): Edit {
    const {bom, body} = stripBom(text);
    const lines = splitLines(body);
    const kept = lines.filter(l => l.text !== IMPORT_LINE);
    if (kept.length === lines.length) return {text, changed: false};
    return {text: bom + kept.map(l => l.text + l.eol).join(''), changed: true};
}

/** Empty for the purpose of deleting a file we created: no bytes, or only a BOM. */
export function isEmptyCss(text: string): boolean {
    return text === '' || text === BOM;
}
