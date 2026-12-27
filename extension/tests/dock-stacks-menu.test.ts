// A stack tile's right-click menu (plan "Right-click menu", DK-40, DK-41):
// its layout, the check on every current choice, a missing folder, and
// what every command writes or calls.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {commandClosesOverview, commandsOf, type MenuEntry, menuFor} from '../src/dock/menu-model.js';
import type {DockItem} from '../src/dock/model.js';
import type {FolderStatus} from '../src/dock/stacks/folder-state.js';
import {
    APPLICATIONS_DEFAULTS, SORT_FIELDS, SORT_ORDERS, STACK_DISPLAYS, STACK_VIEWS, type StackChoices,
} from '../src/dock/stacks/keys.js';
import {
    applicationsMenuTarget, folderMenuTarget, isStackCommand, openLabel, stackMenu, type StackMenuCommand,
    type StackMenuTarget,
} from '../src/dock/stacks/stack-menu.js';

const DOWNLOADS: StackChoices = {sort: 'date-created', order: 'descending', display: 'stack', view: 'fan'};
const folder = (choices: StackChoices = DOWNLOADS, available = true, name = 'Downloads'): StackMenuTarget =>
    ({kind: 'folder', name, choices, available});

/** A compact picture: `# title`, `---`, `[x]` checked, `( )` unchecked, `(off)` insensitive, `A > b | c`. */
function shape(entries: readonly MenuEntry[]): string[] {
    return entries.map(e => {
        if (e.kind === 'separator') return '---';
        if (e.kind === 'title') return `# ${e.label}`;
        if (e.kind === 'submenu') return `${e.label} > ${shape(e.items).join(' | ')}`;
        const mark = e.checked === undefined ? '' : e.checked ? '[x] ' : '( ) ';
        return `${mark}${e.label}${e.sensitive === false ? ' (off)' : ''}`;
    });
}

/** The checked item's label in the section titled `title`. */
function checkedIn(entries: readonly MenuEntry[], title: string): string[] {
    const at = entries.findIndex(e => e.kind === 'title' && e.label === title);
    const out: string[] = [];
    for (const e of entries.slice(at + 1)) {
        if (e.kind !== 'item' || e.checked === undefined) break;
        if (e.checked) out.push(e.label);
    }
    return out;
}

describe('stack menu: a folder stack', () => {
    test('macOS layout: four titled sections with a check on the current choice, Options, then Open', () => {
        assert.deepEqual(shape(stackMenu(folder())), [
            '# Sort by', '( ) Name', '( ) Date Modified', '[x] Date Created', '( ) Kind',
            '# Order', '( ) Ascending', '[x] Descending',
            '# Display as', '( ) Folder', '[x] Stack',
            '# View content as', '[x] Fan', '( ) Grid', '( ) List',
            '---',
            'Options > Remove from Dock | Show in Files',
            '---',
            'Open “Downloads”',
        ]);
    });

    test('every choice of every section is checked when current, and only it', () => {
        for (const sort of SORT_FIELDS) {
            for (const order of SORT_ORDERS) {
                for (const display of STACK_DISPLAYS) {
                    for (const view of STACK_VIEWS) {
                        const m = stackMenu(folder({sort, order, display, view}));
                        const at = (list: readonly string[], v: string) => list.indexOf(v);
                        assert.deepEqual(checkedIn(m, 'Sort by'), [['Name', 'Date Modified', 'Date Created', 'Kind'][at(SORT_FIELDS, sort)]]);
                        assert.deepEqual(checkedIn(m, 'Order'), [['Ascending', 'Descending'][at(SORT_ORDERS, order)]]);
                        assert.deepEqual(checkedIn(m, 'Display as'), [['Folder', 'Stack'][at(STACK_DISPLAYS, display)]]);
                        assert.deepEqual(checkedIn(m, 'View content as'), [['Fan', 'Grid', 'List'][at(STACK_VIEWS, view)]]);
                    }
                }
            }
        }
    });

    test('each item carries its own command, in menu order', () => {
        assert.deepEqual(commandsOf(stackMenu(folder())), [
            {kind: 'stack-sort', sort: 'name'}, {kind: 'stack-sort', sort: 'date-modified'},
            {kind: 'stack-sort', sort: 'date-created'}, {kind: 'stack-sort', sort: 'kind'},
            {kind: 'stack-order', order: 'ascending'}, {kind: 'stack-order', order: 'descending'},
            {kind: 'stack-display', display: 'folder'}, {kind: 'stack-display', display: 'stack'},
            {kind: 'stack-view', view: 'fan'}, {kind: 'stack-view', view: 'grid'}, {kind: 'stack-view', view: 'list'},
            {kind: 'stack-remove'}, {kind: 'stack-show-in-files'}, {kind: 'stack-open'},
        ]);
    });

    test('Open names the folder with macOS quotes', () => {
        assert.equal(openLabel('Work Stuff'), 'Open “Work Stuff”');
        assert.equal(shape(stackMenu(folder(DOWNLOADS, true, 'Incoming'))).at(-1), 'Open “Incoming”');
    });

    test('a folder that cannot be shown: Show in Files and Open insensitive; its choices and Remove still work', () => {
        const m = shape(stackMenu(folder(DOWNLOADS, false)));
        assert.equal(m.at(-1), 'Open “Downloads” (off)');
        assert.equal(m.at(-3), 'Options > Remove from Dock | Show in Files (off)');
        assert.ok(m.slice(0, -4).every(s => !s.includes('(off)')), JSON.stringify(m));
    });

    test('the target from a snapshot: only a missing, non-folder or unreadable folder is unavailable', () => {
        const expect: Record<FolderStatus, boolean> = {
            'loading': true, 'ready': true, 'not-found': false, 'not-folder': false, 'unreadable': false,
        };
        for (const [status, available] of Object.entries(expect) as [FolderStatus, boolean][]) {
            const t = folderMenuTarget({name: 'D', status, choices: DOWNLOADS});
            assert.deepEqual(t, {kind: 'folder', name: 'D', choices: DOWNLOADS, available}, status);
        }
    });

    test('titles are titles: no command, nothing checked', () => {
        const titles = stackMenu(folder()).filter(e => e.kind === 'title');
        assert.deepEqual(titles.map(t => t.kind === 'title' && t.label), ['Sort by', 'Order', 'Display as', 'View content as']);
        assert.ok(titles.every(t => !('command' in t) && !('checked' in t)));
    });
});

describe('stack menu: the Applications stack (S8)', () => {
    const apps = (over: Partial<typeof APPLICATIONS_DEFAULTS> = {}) => applicationsMenuTarget({...APPLICATIONS_DEFAULTS, ...over});

    test('the same layout: Sort by Name only, Options Remove from Dock only, and no Open item (DK-51)', () => {
        const m = stackMenu(apps());
        assert.deepEqual(shape(m), [
            '# Sort by', '[x] Name',
            '# Order', '[x] Ascending', '( ) Descending',
            '# Display as', '[x] Folder', '( ) Stack',
            '# View content as', '( ) Fan', '[x] Grid', '( ) List',
            '---',
            'Options > Remove from Dock',
        ]);
        assert.ok(!commandsOf(m).some(c => c.kind === 'show-app-grid' || c.kind === 'stack-open'));
    });

    test('its checks follow its keys', () => {
        for (const order of SORT_ORDERS) {
            for (const display of STACK_DISPLAYS) {
                for (const view of STACK_VIEWS) {
                    const t = apps({order, display, view});
                    assert.deepEqual(t.choices, {sort: 'name', order, display, view});
                    const m = stackMenu(t);
                    assert.deepEqual(checkedIn(m, 'Sort by'), ['Name']);
                    assert.equal(checkedIn(m, 'Order').length, 1);
                    assert.equal(checkedIn(m, 'Display as').length, 1);
                    assert.equal(checkedIn(m, 'View content as').length, 1);
                    const items = m.filter(e => e.kind === 'item' && e.checked);
                    assert.deepEqual(items.map(e => e.kind === 'item' && e.command).slice(1), [
                        {kind: 'stack-order', order}, {kind: 'stack-display', display}, {kind: 'stack-view', view},
                    ]);
                }
            }
        }
    });
});

describe('stack menu: in the dock\'s menus', () => {
    const item: DockItem = {kind: 'stack', key: 'stack:/d', stack: 'folder', path: '/d'};

    test('a stack item gets its target\'s menu; no target, no menu', () => {
        assert.deepEqual(menuFor(item, () => null, false, () => folder()), stackMenu(folder()));
        assert.equal(menuFor(item, () => null, false, () => null), null);
        assert.equal(menuFor(item, () => null, false), null);
    });

    test('the stack target is asked only for stacks, with the item', () => {
        const asked: unknown[] = [];
        for (const it of [{kind: 'trash', key: 't'}, {kind: 'show-apps', key: 's'}, {kind: 'separator', key: 'x'}] as DockItem[]) {
            menuFor(it, () => null, false, i => {
                asked.push(i);
                return null;
            });
        }
        assert.deepEqual(asked, []);
        menuFor(item, () => null, false, i => {
            asked.push(i);
            return null;
        });
        assert.deepEqual(asked, [item]);
    });

    test('Show in Files and Open close the overview (they open a window); the choices and Remove do not', () => {
        const cmds = commandsOf(stackMenu(folder())) as StackMenuCommand[];
        assert.deepEqual(cmds.filter(commandClosesOverview).map(c => c.kind), ['stack-show-in-files', 'stack-open']);
    });

    test('isStackCommand: the stack menu\'s own commands only', () => {
        assert.ok(commandsOf(stackMenu(folder())).every(isStackCommand));
        for (const kind of ['open', 'show-in-files', 'show-app-grid', 'open-trash', 'toggle-keep']) {
            assert.equal(isStackCommand({kind}), false, kind);
        }
    });
});
