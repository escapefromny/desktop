// What a stack menu's commands do (DK-40, DK-41, DK-44): every write
// through `editStacks`, every no-op (the choice already in effect, the
// current Sort by keeping Order), Remove from Dock with its duplicates,
// the FileManager1 calls, and the Applications stack's own keys.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {parseStacks, type RawStack} from '../src/dock/stacks/entries.js';
import {
    APPLICATIONS_DEFAULTS, type ApplicationsStackConfig, defaultOrder, SORT_FIELDS, SORT_ORDERS, STACK_DISPLAYS,
    STACK_VIEWS,
} from '../src/dock/stacks/keys.js';
import type {StackItem} from '../src/dock/stacks/placement.js';
import {stackCommandAction, type StackMenuCommand, type StackStore} from '../src/dock/stacks/stack-menu.js';

const ENV = {downloadDir: '/home/u/Downloads'};
const DL = '/home/u/Downloads';
const DL_ITEM: StackItem = {kind: 'stack', key: `stack:${DL}`, stack: 'folder', path: DL};
const APPS_ITEM: StackItem = {kind: 'stack', key: 'stack:apps', stack: 'applications'};

const STORED: RawStack[] = [
    {'path': 'xdg:download', 'sort': 'date-created', 'order': 'descending', 'display': 'stack', 'view': 'fan', 'x-a': '1'},
    {path: '/home/u/Work'},
    {sort: 'kind'},
    {path: '/home/u/Downloads/', view: 'list'},
];

const store = (stacks: unknown = STORED, applications: ApplicationsStackConfig = APPLICATIONS_DEFAULTS): StackStore =>
    ({stacks, env: ENV, applications});
const written = (cmd: StackMenuCommand, item = DL_ITEM, s = store()) => {
    const a = stackCommandAction(cmd, item, s);
    return a.kind === 'write' && a.write.kind === 'stacks' ? a.write.value : null;
};

describe('stack menu actions: a folder stack\'s choices', () => {
    test('a new Sort by writes it with that field\'s own Order, only on the shown entry, keeping the rest', () => {
        for (const sort of SORT_FIELDS.filter(f => f !== 'date-created')) {
            const v = written({kind: 'stack-sort', sort});
            assert.deepEqual(v, [{...STORED[0], sort, order: defaultOrder(sort)}, ...STORED.slice(1)], sort);
        }
    });

    test('a new Sort by resets Order from either order (DK-41)', () => {
        for (const from of SORT_FIELDS) {
            for (const order of SORT_ORDERS) {
                for (const sort of SORT_FIELDS.filter(f => f !== from)) {
                    const v = written({kind: 'stack-sort', sort}, DL_ITEM, store([{path: DL, sort: from, order}]));
                    assert.deepEqual(v, [{path: DL, sort, order: defaultOrder(sort)}], `${from}/${order} -> ${sort}`);
                }
            }
        }
    });

    test('the current Sort by changes nothing: no write, Order kept (K1-01)', () => {
        for (const sort of SORT_FIELDS) {
            for (const order of SORT_ORDERS) {
                const a = stackCommandAction({kind: 'stack-sort', sort}, DL_ITEM, store([{path: DL, sort, order}]));
                assert.deepEqual(a, {kind: 'none'}, `${sort}/${order}`);
            }
        }
    });

    test('the current Sort by counts the effective one: a missing sort is the folder\'s default', () => {
        assert.deepEqual(stackCommandAction({kind: 'stack-sort', sort: 'date-created'}, DL_ITEM,
            store([{path: 'xdg:download', order: 'ascending'}])), {kind: 'none'});
        assert.deepEqual(stackCommandAction({kind: 'stack-sort', sort: 'name'}, DL_ITEM,
            store([{path: 'xdg:download', order: 'ascending'}])), {kind: 'write', write: {kind: 'stacks',
            value: [{path: 'xdg:download', order: 'ascending', sort: 'name'}]}});
    });

    test('Order, Display as and View content as write only their own field', () => {
        assert.deepEqual(written({kind: 'stack-order', order: 'ascending'}), [{...STORED[0], order: 'ascending'}, ...STORED.slice(1)]);
        assert.deepEqual(written({kind: 'stack-display', display: 'folder'}), [{...STORED[0], display: 'folder'}, ...STORED.slice(1)]);
        for (const view of ['grid', 'list'] as const) {
            assert.deepEqual(written({kind: 'stack-view', view}), [{...STORED[0], view}, ...STORED.slice(1)], view);
        }
    });

    test('a choice already in effect writes nothing', () => {
        for (const cmd of [{kind: 'stack-order', order: 'descending'}, {kind: 'stack-display', display: 'stack'},
            {kind: 'stack-view', view: 'fan'}] as StackMenuCommand[]) {
            assert.deepEqual(stackCommandAction(cmd, DL_ITEM, store()), {kind: 'none'}, cmd.kind);
        }
    });

    test('every value of every section, on a stack that has none stored, writes exactly that field', () => {
        const work: StackItem = {kind: 'stack', key: 'stack:/w', stack: 'folder', path: '/w'};
        const one = [{path: '/w'}];
        const cases: [StackMenuCommand, string, string, string][] = [
            ...SORT_ORDERS.map(o => [{kind: 'stack-order', order: o}, 'order', o, 'ascending'] as [StackMenuCommand, string, string, string]),
            ...STACK_DISPLAYS.map(d => [{kind: 'stack-display', display: d}, 'display', d, 'folder'] as [StackMenuCommand, string, string, string]),
            ...STACK_VIEWS.map(v => [{kind: 'stack-view', view: v}, 'view', v, 'grid'] as [StackMenuCommand, string, string, string]),
        ];
        for (const [cmd, field, value, current] of cases) {
            const a = stackCommandAction(cmd, work, store(one));
            if (value === current) assert.deepEqual(a, {kind: 'none'}, `${field}=${value}`);
            else assert.deepEqual(a, {kind: 'write', write: {kind: 'stacks', value: [{path: '/w', [field]: value}]}}, `${field}=${value}`);
        }
    });

    test('a folder that is not listed (removed meanwhile) writes nothing', () => {
        const gone: StackItem = {kind: 'stack', key: 'stack:/gone', stack: 'folder', path: '/gone'};
        for (const cmd of [{kind: 'stack-sort', sort: 'kind'}, {kind: 'stack-order', order: 'ascending'},
            {kind: 'stack-display', display: 'folder'}, {kind: 'stack-view', view: 'list'}, {kind: 'stack-remove'}] as StackMenuCommand[]) {
            assert.deepEqual(stackCommandAction(cmd, gone, store()), {kind: 'none'}, cmd.kind);
        }
    });
});

describe('stack menu actions: Options and Open', () => {
    test('Remove from Dock removes the entry and its ignored duplicate, nothing else, no confirmation', () => {
        const v = written({kind: 'stack-remove'});
        assert.deepEqual(v, [STORED[1], STORED[2]]);
        assert.deepEqual(parseStacks(v, ENV).map(e => e.resolvedPath), ['/home/u/Work']);
    });

    test('Remove from Dock of the last stack leaves an empty list (written, not reset to the default)', () => {
        assert.deepEqual(written({kind: 'stack-remove'}, DL_ITEM, store([{path: 'xdg:download'}])), []);
    });

    test('Show in Files is ShowItems on the folder; Open is ShowFolders on it (DK-44); nothing written', () => {
        assert.deepEqual(stackCommandAction({kind: 'stack-show-in-files'}, DL_ITEM, store()), {kind: 'show-items', path: DL});
        assert.deepEqual(stackCommandAction({kind: 'stack-open'}, DL_ITEM, store()), {kind: 'show-folders', path: DL});
    });

    test('the stored value is never changed in place', () => {
        const before = JSON.stringify(STORED);
        for (const cmd of [{kind: 'stack-sort', sort: 'name'}, {kind: 'stack-order', order: 'ascending'},
            {kind: 'stack-display', display: 'folder'}, {kind: 'stack-view', view: 'list'}, {kind: 'stack-remove'}] as StackMenuCommand[]) {
            stackCommandAction(cmd, DL_ITEM, store());
        }
        assert.equal(JSON.stringify(STORED), before);
    });
});

describe('stack menu actions: the Applications stack (S8)', () => {
    const apps = (over: Partial<ApplicationsStackConfig> = {}) => store(STORED, {...APPLICATIONS_DEFAULTS, ...over});

    test('Order, Display as and View content as write its own keys; the current value writes nothing', () => {
        const keyOf = {order: 'dock-stacks-applications-order', display: 'dock-stacks-applications-display',
            view: 'dock-stacks-applications-view'};
        const cases: [StackMenuCommand, 'order' | 'display' | 'view', string][] = [
            ...SORT_ORDERS.map(o => [{kind: 'stack-order', order: o}, 'order', o] as [StackMenuCommand, 'order', string]),
            ...STACK_DISPLAYS.map(d => [{kind: 'stack-display', display: d}, 'display', d] as [StackMenuCommand, 'display', string]),
            ...STACK_VIEWS.map(v => [{kind: 'stack-view', view: v}, 'view', v] as [StackMenuCommand, 'view', string]),
        ];
        for (const [cmd, field, value] of cases) {
            const a = stackCommandAction(cmd, APPS_ITEM, apps());
            if (value === APPLICATIONS_DEFAULTS[field]) assert.deepEqual(a, {kind: 'none'}, `${field}=${value}`);
            else assert.deepEqual(a, {kind: 'write', write: {kind: 'string', key: keyOf[field], value}}, `${field}=${value}`);
        }
    });

    test('Remove from Dock turns the Show Applications switch off; never touches dock-stacks', () => {
        assert.deepEqual(stackCommandAction({kind: 'stack-remove'}, APPS_ITEM, apps()),
            {kind: 'write', write: {kind: 'boolean', key: 'dock-stacks-show-applications', value: false}});
        assert.deepEqual(stackCommandAction({kind: 'stack-remove'}, APPS_ITEM, apps({show: false})), {kind: 'none'});
    });

    test('Sort by (Name only), Show in Files and Open do nothing here', () => {
        for (const cmd of [...SORT_FIELDS.map(sort => ({kind: 'stack-sort', sort})), {kind: 'stack-show-in-files'},
            {kind: 'stack-open'}] as StackMenuCommand[]) {
            assert.deepEqual(stackCommandAction(cmd, APPS_ITEM, apps()), {kind: 'none'}, JSON.stringify(cmd));
        }
    });

    test('a value outside the key\'s choices writes nothing', () => {
        assert.deepEqual(stackCommandAction({kind: 'stack-view', view: 'cover' as never}, APPS_ITEM, apps()), {kind: 'none'});
    });
});
