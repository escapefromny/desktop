// The stacks' schema keys (DK-40), the Applications stack's settings, the
// per-folder defaults and the stored format: the schema default read back
// through the parser, and edits written in the `aa{ss}` text form and read
// back unchanged.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

import {type RawStack, parseStacks, rawStacks} from '../src/dock/stacks/entries.js';
import {editStacks} from '../src/dock/stacks/edit.js';
import {
    APPLICATIONS_DEFAULTS, APPLICATIONS_DISPLAY_KEY, APPLICATIONS_ORDER_KEY, APPLICATIONS_VIEW_KEY, applicationsKeyFor,
    defaultOrder, folderDefaults, readApplicationsStack, SHOW_APPLICATIONS_KEY, SORT_FIELDS, SORT_ORDERS,
    STACK_DISPLAYS, STACK_KEYS, STACK_VIEWS, STACKS_KEY,
} from '../src/dock/stacks/keys.js';

const SCHEMA = readFileSync('schemas/org.gnome.shell.extensions.escapefromny.gschema.xml', 'utf8');

function keyBlock(name: string): {type: string; body: string} {
    const m = SCHEMA.match(new RegExp(`<key name="${name}" type="([^"]+)">([\\s\\S]*?)</key>`));
    assert.ok(m, `schema has ${name}`);
    return {type: m[1], body: m[2]};
}

function defaultOf(name: string): string {
    const m = keyBlock(name).body.match(/<default>([\s\S]*?)<\/default>/);
    assert.ok(m, `${name} has a default`);
    return m[1];
}

function choicesOf(name: string): string[] {
    return [...keyBlock(name).body.matchAll(/<choice value="([^"]+)"\/>/g)].map(m => m[1]);
}

/** GVariant text of an `aa{ss}` value (string values only, as GLib prints them). */
function toText(value: readonly RawStack[]): string {
    const q = (s: string) => `'${s.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`;
    return `[${value.map(e => `{${Object.entries(e).map(([k, v]) => `${q(k)}: ${q(v)}`).join(', ')}}`).join(', ')}]`;
}

/** Reads the text `toText` writes (and the schema's default) back. */
function fromText(text: string): Record<string, string>[] {
    const s = text.trim();
    assert.ok(s.startsWith('[') && s.endsWith(']'), text);
    const str = String.raw`'((?:[^'\\]|\\.)*)'`;
    const unq = (x: string) => x.replace(/\\(.)/g, '$1');
    return [...s.matchAll(/\{([^{}]*)\}/g)].map(m => {
        const out: Record<string, string> = {};
        for (const p of m[1].matchAll(new RegExp(`${str}\\s*:\\s*${str}`, 'g'))) out[unq(p[1])] = unq(p[2]);
        return out;
    });
}

const ENV = {downloadDir: '/home/u/Downloads'};

class FakeSettings {
    values = new Map<string, boolean | string>();
    get_boolean(key: string): boolean {
        const v = this.values.get(key);
        return typeof v === 'boolean' ? v : true;
    }
    get_string(key: string): string | null {
        const v = this.values.get(key);
        return typeof v === 'string' ? v : null;
    }
}

describe('stacks keys: schema', () => {
    test('dock-stacks is aa{ss} with one Downloads entry, its defaults written out', () => {
        assert.equal(keyBlock(STACKS_KEY).type, 'aa{ss}');
        assert.deepEqual(fromText(defaultOf(STACKS_KEY)), [
            {path: 'xdg:download', sort: 'date-created', order: 'descending', display: 'stack', view: 'fan'},
        ]);
    });

    test('the schema default reads as the Downloads stack with the plan\'s defaults', () => {
        const [entry, ...rest] = parseStacks(fromText(defaultOf(STACKS_KEY)), ENV);
        assert.equal(rest.length, 0);
        assert.deepEqual(entry, {
            path: 'xdg:download', resolvedPath: '/home/u/Downloads', downloads: true, index: 0,
            ...folderDefaults(true),
        });
    });

    test('the Applications keys: types, defaults and choices', () => {
        assert.equal(keyBlock(SHOW_APPLICATIONS_KEY).type, 'b');
        assert.equal(defaultOf(SHOW_APPLICATIONS_KEY), 'true');
        const cases: [string, string, readonly string[]][] = [
            [APPLICATIONS_ORDER_KEY, "'ascending'", SORT_ORDERS],
            [APPLICATIONS_DISPLAY_KEY, "'folder'", STACK_DISPLAYS],
            [APPLICATIONS_VIEW_KEY, "'grid'", STACK_VIEWS],
        ];
        for (const [key, def, choices] of cases) {
            assert.equal(keyBlock(key).type, 's', key);
            assert.equal(defaultOf(key), def, key);
            assert.deepEqual(choicesOf(key), [...choices], key);
        }
        assert.equal(`'${APPLICATIONS_DEFAULTS.order}'`, defaultOf(APPLICATIONS_ORDER_KEY));
        assert.equal(`'${APPLICATIONS_DEFAULTS.display}'`, defaultOf(APPLICATIONS_DISPLAY_KEY));
        assert.equal(`'${APPLICATIONS_DEFAULTS.view}'`, defaultOf(APPLICATIONS_VIEW_KEY));
    });

    test('every stacks key is in the schema with a summary and a description, and no sort key for apps', () => {
        for (const key of STACK_KEYS) {
            assert.match(keyBlock(key).body, /<summary>[^<]+<\/summary>/, key);
            assert.match(keyBlock(key).body, /<description>[^<]+<\/description>/, key);
        }
        assert.doesNotMatch(SCHEMA, /dock-stacks-applications-sort/);
    });
});

describe('stacks keys: defaults', () => {
    test('dates default to newest first, Name and Kind to A to Z', () => {
        assert.deepEqual(SORT_FIELDS.map(defaultOrder), ['ascending', 'descending', 'descending', 'ascending']);
    });

    test('Downloads and other folders follow the plan\'s table', () => {
        assert.deepEqual(folderDefaults(true), {sort: 'date-created', order: 'descending', display: 'stack', view: 'fan'});
        assert.deepEqual(folderDefaults(false), {sort: 'name', order: 'ascending', display: 'folder', view: 'grid'});
    });
});

describe('stacks keys: the Applications stack', () => {
    test('reads every key', () => {
        const s = new FakeSettings();
        s.values.set(SHOW_APPLICATIONS_KEY, false);
        s.values.set(APPLICATIONS_ORDER_KEY, 'descending');
        s.values.set(APPLICATIONS_DISPLAY_KEY, 'stack');
        s.values.set(APPLICATIONS_VIEW_KEY, 'list');
        assert.deepEqual(readApplicationsStack(s),
            {show: false, sort: 'name', order: 'descending', display: 'stack', view: 'list'});
    });

    test('out-of-schema or missing strings take the defaults; sort is always name', () => {
        const s = new FakeSettings();
        s.values.set(APPLICATIONS_ORDER_KEY, 'Descending');
        s.values.set(APPLICATIONS_DISPLAY_KEY, '');
        assert.deepEqual(readApplicationsStack(s), {...APPLICATIONS_DEFAULTS});
    });

    test('each choice writes to its own key', () => {
        assert.equal(applicationsKeyFor('order'), APPLICATIONS_ORDER_KEY);
        assert.equal(applicationsKeyFor('display'), APPLICATIONS_DISPLAY_KEY);
        assert.equal(applicationsKeyFor('view'), APPLICATIONS_VIEW_KEY);
    });
});

describe('stacks keys: stored format round trip', () => {
    const start: RawStack[] = [
        {path: 'xdg:download', sort: 'date-created', order: 'descending', display: 'stack', view: 'fan', 'x-pin': "it's"},
        {path: '/home/u/Work Files', colour: 'red'},
    ];

    test('every edit gives string-only dictionaries that survive the text form', () => {
        const edits = [
            {kind: 'set-sort', path: '/home/u/Downloads', sort: 'kind'},
            {kind: 'set-order', path: '/home/u/Work Files', order: 'descending'},
            {kind: 'set-display', path: '/home/u/Work Files', display: 'stack'},
            {kind: 'set-view', path: '/home/u/Downloads', view: 'list'},
            {kind: 'add', path: '/srv/share'},
            {kind: 'remove', path: '/home/u/Work Files'},
            {kind: 'move', path: '/home/u/Work Files', to: 0},
        ] as const;
        for (const edit of edits) {
            const out = editStacks(start, edit, ENV);
            for (const e of out) for (const v of Object.values(e)) assert.equal(typeof v, 'string');
            assert.deepEqual(fromText(toText(out)), out, edit.kind);
            assert.deepEqual(parseStacks(fromText(toText(out)), ENV), parseStacks(out, ENV), edit.kind);
        }
    });

    test('reading what was written changes nothing', () => {
        assert.deepEqual(rawStacks(fromText(toText(start))), start);
    });
});
