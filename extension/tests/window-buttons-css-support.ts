// Reading the shipped window-button stylesheets and glyphs for the node
// tests: a small parser for the subset of CSS they use (comments,
// @define-color, one level of @media, plain rules) and helpers for the SVGs.

import {readFileSync} from 'node:fs';

import {SHIPPED_DIR, type Toolkit} from '../src/window-buttons/shipped.js';

export const ROOT = `resources/${SHIPPED_DIR}`;

export interface Rule {
    selectors: string[];
    decls: Map<string, string>;
    media: string | null;
}

export interface Sheet {
    defines: Map<string, string>;
    rules: Rule[];
    /** True when every @define-color comes before the first rule. */
    lastDefineBeforeRules: boolean;
    urls: string[];
}

export const read = (toolkit: Toolkit, name: string): string =>
    readFileSync(`${ROOT}/${toolkit}/${name}`, 'utf8');

export function stripComments(css: string): string {
    return css.replace(/\/\*[\s\S]*?\*\//g, '');
}

function parseDecls(body: string): Map<string, string> {
    const decls = new Map<string, string>();
    for (const part of body.split(';')) {
        const at = part.indexOf(':');
        if (at < 0) {
            if (part.trim() !== '') throw new Error(`bad declaration: ${part.trim()}`);
            continue;
        }
        const name = part.slice(0, at).trim();
        if (decls.has(name)) throw new Error(`duplicate property ${name}`);
        decls.set(name, part.slice(at + 1).trim());
    }
    return decls;
}

function parseBlock(css: string, media: string | null, sheet: Sheet): void {
    let rest = css.trim();
    while (rest !== '') {
        if (rest.startsWith('@define-color')) {
            const end = rest.indexOf(';');
            const m = /^@define-color\s+([A-Za-z0-9_]+)\s+(.+)$/.exec(rest.slice(0, end).trim());
            if (!m) throw new Error(`bad @define-color: ${rest.slice(0, end)}`);
            if (sheet.rules.length > 0) sheet.lastDefineBeforeRules = false;
            sheet.defines.set(m[1], m[2].trim());
            rest = rest.slice(end + 1).trim();
            continue;
        }
        const open = rest.indexOf('{');
        if (open < 0) throw new Error(`trailing text: ${rest}`);
        const head = rest.slice(0, open).trim();
        if (head.startsWith('@media')) {
            let depth = 0;
            let i = open;
            for (; i < rest.length; i++) {
                if (rest[i] === '{') depth++;
                else if (rest[i] === '}' && --depth === 0) break;
            }
            parseBlock(rest.slice(open + 1, i), head.slice('@media'.length).trim(), sheet);
            rest = rest.slice(i + 1).trim();
            continue;
        }
        if (head.startsWith('@')) throw new Error(`unexpected at-rule ${head}`);
        const close = rest.indexOf('}', open);
        sheet.rules.push({
            selectors: head.split(',').map(s => s.trim().replace(/\s+/g, ' ')),
            decls: parseDecls(rest.slice(open + 1, close)),
            media,
        });
        rest = rest.slice(close + 1).trim();
    }
}

export function parseSheet(css: string): Sheet {
    const sheet: Sheet = {defines: new Map(), rules: [], lastDefineBeforeRules: true, urls: []};
    const bare = stripComments(css);
    parseBlock(bare, null, sheet);
    sheet.urls = [...bare.matchAll(/url\(\s*"([^"]*)"\s*\)/g)].map(m => m[1]);
    return sheet;
}

export const sheetOf = (toolkit: Toolkit): Sheet => parseSheet(read(toolkit, 'window-buttons.css'));

/** The rules (in file order) that have a selector matching `pred`. */
export function rulesWhere(sheet: Sheet, pred: (selector: string) => boolean): Rule[] {
    return sheet.rules.filter(r => r.selectors.some(pred));
}

/** #RRGGBB, upper case, from #RGB / #RRGGBB in any case. */
export function hex(color: string): string {
    const m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(color.trim());
    if (!m) throw new Error(`not a hex colour: ${color}`);
    const h = m[1].length === 3 ? [...m[1]].map(c => c + c).join('') : m[1];
    return `#${h.toUpperCase()}`;
}

/** The colour with each channel halved (a 50 % black tint), rounded. */
export function halfBlack(color: string): string {
    const h = hex(color);
    const ch = [1, 3, 5].map(i => Math.round(parseInt(h.slice(i, i + 2), 16) / 2));
    return `#${ch.map(c => c.toString(16).padStart(2, '0')).join('').toUpperCase()}`;
}

export interface XmlElement {
    name: string;
    attrs: Map<string, string>;
}

/**
 * Checks that `xml` is a well-formed, self-contained element tree (no
 * prolog, doctype, processing instructions, CDATA or entity references
 * other than the five predefined ones) and returns its elements in order.
 */
export function parseXml(xml: string): XmlElement[] {
    const out: XmlElement[] = [];
    const stack: string[] = [];
    const tag = /<(\/?)([A-Za-z][\w:-]*)((?:\s+[\w:-]+\s*=\s*"[^"<]*")*)\s*(\/?)>/y;
    let i = 0;
    let rootClosed = false;
    while (i < xml.length) {
        const lt = xml.indexOf('<', i);
        const textEnd = lt < 0 ? xml.length : lt;
        const text = xml.slice(i, textEnd);
        if (/&(?!(?:amp|lt|gt|quot|apos);)/.test(text)) throw new Error('entity reference');
        if (text.trim() !== '' && (stack.length === 0 || rootClosed)) throw new Error('text outside the root');
        if (lt < 0) break;
        tag.lastIndex = lt;
        const m = tag.exec(xml);
        if (!m) throw new Error(`malformed markup at ${lt}: ${xml.slice(lt, lt + 20)}`);
        const [whole, closing, name, attrText, selfClosing] = m;
        if (closing) {
            if (attrText || selfClosing) throw new Error(`malformed end tag ${name}`);
            if (stack.pop() !== name) throw new Error(`mismatched </${name}>`);
            if (stack.length === 0) rootClosed = true;
        } else {
            if (rootClosed) throw new Error('second root element');
            const attrs = new Map<string, string>();
            for (const a of attrText.matchAll(/([\w:-]+)\s*=\s*"([^"]*)"/g)) {
                if (attrs.has(a[1])) throw new Error(`duplicate attribute ${a[1]}`);
                attrs.set(a[1], a[2]);
            }
            out.push({name, attrs});
            if (!selfClosing) stack.push(name);
            else if (stack.length === 0) rootClosed = true;
        }
        i = lt + whole.length;
    }
    if (stack.length !== 0 || !rootClosed) throw new Error('unclosed element');
    return out;
}

// -- A small cascade for the selectors the stylesheets use ------------------

/** One node of a widget path: CSS name, style classes and state pseudo-classes. */
export interface Node {
    name: string;
    classes: string[];
    states: string[];
}

interface Compound {
    name: string | null;
    classes: string[];
    pseudos: string[];
}

function compound(text: string): Compound {
    const m = /^([a-z][a-z-]*)?((?:[.:][A-Za-z][\w-]*)*)$/.exec(text);
    if (!m) throw new Error(`unsupported selector part: ${text}`);
    const parts = [...(m[2] ?? '').matchAll(/([.:])([\w-]+)/g)];
    return {
        name: m[1] ?? null,
        classes: parts.filter(p => p[1] === '.').map(p => p[2]),
        pseudos: parts.filter(p => p[1] === ':').map(p => p[2]),
    };
}

/** Compounds right to left, each with the combinator to its left (' ' or '>'). */
function parseSelector(selector: string): {c: Compound; comb: string}[] {
    const tokens = selector.replace(/\s*>\s*/g, ' > ').trim().split(/\s+/);
    const out: {c: Compound; comb: string}[] = [];
    for (let i = tokens.length - 1; i >= 0; i--) {
        if (tokens[i] === '>') continue;
        const comb = i > 0 && tokens[i - 1] === '>' ? '>' : ' ';
        out.push({c: compound(tokens[i]), comb});
    }
    return out;
}

/** (classes + pseudo-classes, element names); no selector here uses ids. */
export function specificity(selector: string): [number, number] {
    let a = 0;
    let b = 0;
    for (const {c} of parseSelector(selector)) {
        a += c.classes.length + c.pseudos.length;
        if (c.name) b++;
    }
    return [a, b];
}

function matchesNode(c: Compound, n: Node): boolean {
    return (c.name === null || c.name === n.name) &&
        c.classes.every(k => n.classes.includes(k)) &&
        c.pseudos.every(p => n.states.includes(p));
}

export function matches(selector: string, path: Node[]): boolean {
    const parts = parseSelector(selector);
    const walk = (pi: number, ni: number): boolean => {
        if (pi === parts.length) return true;
        if (ni < 0 || !matchesNode(parts[pi].c, path[ni])) return false;
        if (pi + 1 === parts.length) return true;
        if (parts[pi].comb === '>') return walk(pi + 1, ni - 1);
        for (let k = ni - 1; k >= 0; k--) if (walk(pi + 1, k)) return true;
        return false;
    };
    return walk(0, path.length - 1);
}

/**
 * The value of `prop` on the last node of `path`, from this sheet alone:
 * highest specificity wins, then the later rule. `dark` selects whether
 * `@media (prefers-color-scheme: dark)` applies. Undefined when no rule
 * sets it.
 */
export function computed(sheet: Sheet, path: Node[], prop: string, dark = false): string | undefined {
    let best: {spec: [number, number]; value: string} | undefined;
    for (const rule of sheet.rules) {
        if (rule.media !== null && !(dark && rule.media === '(prefers-color-scheme: dark)')) continue;
        const value = rule.decls.get(prop);
        if (value === undefined) continue;
        for (const sel of rule.selectors) {
            if (!matches(sel, path)) continue;
            const spec = specificity(sel);
            // Rules come in file order, so a tie in specificity goes to this one.
            if (!best || spec[0] > best.spec[0] || (spec[0] === best.spec[0] && spec[1] >= best.spec[1]))
                best = {spec, value};
        }
    }
    return best?.value;
}
