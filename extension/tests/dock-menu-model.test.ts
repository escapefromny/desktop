import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import type {AppMenuFacts, MenuCommand, MenuEntry} from '../src/dock/menu-model.js';
import {appMenu, commandClosesOverview, commandLaunches, commandsOf, joinSections, LABELS, menuFor, showAppsMenu, trashMenu, windowLabel} from '../src/dock/menu-model.js';
import type {DockItem} from '../src/dock/model.js';

const facts = (over: Partial<AppMenuFacts> = {}): AppMenuFacts => ({
    name: 'Files',
    state: 'running',
    windows: [{id: 7, title: 'Home', focused: true}, {id: 3, title: 'Documents', focused: false}],
    actions: [{id: 'new-window', name: 'New Window'}],
    pinned: true,
    hasDesktopFile: true,
    favoritesWritable: true,
    openAtLogin: false,
    ...over,
});

/** A compact picture of a menu: labels, `---` for separators, `[x]` for checked, `(off)` for insensitive. */
function shape(entries: readonly MenuEntry[]): string[] {
    return entries.map(e => {
        if (e.kind === 'separator') return '---';
        if (e.kind === 'title') return `# ${e.label}`;
        if (e.kind === 'submenu') return `${e.label} > ${shape(e.items).join(' | ')}`;
        return `${e.checked ? '[x] ' : ''}${e.label}${e.sensitive === false ? ' (off)' : ''}`;
    });
}

describe('dock menu: an app', () => {
    test('running with several windows: windows by creation order, actions, options, then show all / hide / quit', () => {
        assert.deepEqual(shape(appMenu(facts())), [
            'Documents', '[x] Home', '---',
            'New Window', '---',
            'Options > [x] Keep in Dock | Open at Login | Show in Files', '---',
            'Show All Windows', 'Hide', 'Quit',
        ]);
    });

    test('window entries activate their window, actions launch theirs', () => {
        const cmds = commandsOf(appMenu(facts()));
        assert.deepEqual(cmds.slice(0, 3), [
            {kind: 'activate-window', window: 3},
            {kind: 'activate-window', window: 7},
            {kind: 'launch-action', action: 'new-window'},
        ]);
        assert.deepEqual(cmds.slice(3).map(c => c.kind),
            ['toggle-keep', 'toggle-login', 'show-in-files', 'show-all-windows', 'hide', 'quit']);
    });

    test('one window lists no windows (macOS)', () => {
        const m = appMenu(facts({windows: [{id: 1, title: 'Only', focused: true}]}));
        assert.equal(shape(m)[0], 'New Window');
        assert.ok(!commandsOf(m).some(c => c.kind === 'activate-window'));
    });

    test('no windows: Hide is there but insensitive', () => {
        const m = appMenu(facts({windows: [], state: 'starting'}));
        assert.deepEqual(shape(m).slice(-3), ['Show All Windows', 'Hide (off)', 'Quit']);
    });

    test('stopped: Open instead of Show All Windows, Hide and Quit, and no windows', () => {
        const m = appMenu(facts({state: 'stopped'}));
        assert.deepEqual(shape(m), [
            'New Window', '---',
            'Options > [x] Keep in Dock | Open at Login | Show in Files', '---',
            'Open',
        ]);
        assert.deepEqual(commandsOf(m).at(-1), {kind: 'open'});
    });

    test('starting counts as running', () => {
        assert.deepEqual(shape(appMenu(facts({state: 'starting'}))).slice(-3), ['Show All Windows', 'Hide', 'Quit']);
    });

    test('Keep in Dock and Open at Login show their state', () => {
        const m = appMenu(facts({pinned: false, openAtLogin: true}));
        const options = m.find(e => e.kind === 'submenu');
        assert.ok(options && options.kind === 'submenu');
        assert.deepEqual(shape(options.items), ['Keep in Dock', '[x] Open at Login', 'Show in Files']);
    });

    test('Keep in Dock is insensitive when favorites cannot be written', () => {
        const options = appMenu(facts({favoritesWritable: false})).find(e => e.kind === 'submenu');
        assert.ok(options && options.kind === 'submenu');
        assert.equal(shape(options.items)[0], '[x] Keep in Dock (off)');
    });

    test('a window-backed app (no .desktop file) has no Options and no actions', () => {
        const m = appMenu(facts({hasDesktopFile: false, actions: [], pinned: false}));
        assert.deepEqual(shape(m), ['Documents', '[x] Home', '---', 'Show All Windows', 'Hide', 'Quit']);
    });

    test('no actions leaves no empty section or doubled separator', () => {
        const m = appMenu(facts({actions: []}));
        assert.deepEqual(shape(m), [
            'Documents', '[x] Home', '---',
            'Options > [x] Keep in Dock | Open at Login | Show in Files', '---',
            'Show All Windows', 'Hide', 'Quit',
        ]);
    });

    test('actions with blank names are left out', () => {
        const m = appMenu(facts({actions: [{id: 'a', name: '  '}, {id: 'b', name: 'B'}], windows: []}));
        assert.deepEqual(commandsOf(m)[0], {kind: 'launch-action', action: 'b'});
    });

    test('untitled windows take the app name', () => {
        const m = appMenu(facts({windows: [{id: 1, title: '', focused: false}, {id: 2, title: ' ', focused: false}]}));
        assert.deepEqual(shape(m).slice(0, 2), ['Files', 'Files']);
    });

    test('a stopped app with windows listed (stale) still lists none', () => {
        const m = appMenu(facts({state: 'stopped'}));
        assert.ok(!commandsOf(m).some(c => c.kind === 'activate-window'));
    });

    test('the menu never starts or ends with a separator', () => {
        for (const over of [{}, {actions: []}, {windows: []}, {hasDesktopFile: false, actions: []},
            {state: 'stopped' as const, actions: [], hasDesktopFile: false}]) {
            const m = appMenu(facts(over));
            assert.notEqual(m[0].kind, 'separator');
            assert.notEqual(m.at(-1)!.kind, 'separator');
            m.forEach((e, i) => assert.ok(!(e.kind === 'separator' && m[i + 1]?.kind === 'separator')));
        }
    });
});

describe('dock menu: the other items', () => {
    test('Trash: Open, then Empty Trash, insensitive while empty', () => {
        assert.deepEqual(shape(trashMenu(true)), ['Open', '---', 'Empty Trash']);
        assert.deepEqual(shape(trashMenu(false)), ['Open', '---', 'Empty Trash (off)']);
        assert.deepEqual(commandsOf(trashMenu(true)), [{kind: 'open-trash'}, {kind: 'empty-trash'}]);
    });

    test('Show Apps: Open shows the app grid', () => {
        assert.deepEqual(commandsOf(showAppsMenu()), [{kind: 'show-app-grid'}]);
    });

    test('menuFor picks by kind; separators have none; unreadable app facts give none', () => {
        const app: DockItem = {kind: 'app', key: 'app:a', appId: 'a.desktop', pinned: true, running: false};
        const asked: string[] = [];
        const got = menuFor(app, id => {
            asked.push(id);
            return facts({state: 'stopped'});
        }, false);
        assert.deepEqual(asked, ['a.desktop']);
        assert.equal(shape(got!).at(-1), 'Open');
        assert.equal(menuFor(app, () => null, false), null);
        assert.equal(menuFor({kind: 'separator', key: 's'}, () => facts(), true), null);
        assert.deepEqual(shape(menuFor({kind: 'trash', key: 't'}, () => facts(), true)!), shape(trashMenu(true)));
        assert.deepEqual(menuFor({kind: 'show-apps', key: 'show-apps'}, () => facts(), true), showAppsMenu());
    });

    test('non-app items never ask for app facts', () => {
        for (const item of [{kind: 'trash', key: 't'}, {kind: 'show-apps', key: 's'}, {kind: 'separator', key: 'x'}] as DockItem[]) {
            menuFor(item, () => {
                throw new Error('asked');
            }, false);
        }
    });
});

describe('dock menu helpers', () => {
    test('joinSections skips empty sections', () => {
        const a: MenuEntry = {kind: 'item', label: 'a', command: {kind: 'open'}};
        assert.deepEqual(joinSections([]), []);
        assert.deepEqual(joinSections([[], [a], [], []]), [a]);
        assert.deepEqual(joinSections([[a], [], [a]]), [a, {kind: 'separator'}, a]);
    });

    test('windowLabel trims and falls back', () => {
        assert.equal(windowLabel('  x ', 'App'), 'x');
        assert.equal(windowLabel('', 'App'), 'App');
    });

    test('labels are macOS wording', () => {
        assert.deepEqual([LABELS.keep, LABELS.login, LABELS.showInFiles, LABELS.showAll, LABELS.hide, LABELS.quit, LABELS.open, LABELS.emptyTrash],
            ['Keep in Dock', 'Open at Login', 'Show in Files', 'Show All Windows', 'Hide', 'Quit', 'Open', 'Empty Trash']);
    });
});

describe('dock menu: which commands launch the app (for the opening bounce) and close the overview', () => {
    const all: MenuCommand[] = [
        {kind: 'activate-window', window: 1}, {kind: 'launch-action', action: 'new-window'},
        {kind: 'toggle-keep'}, {kind: 'toggle-login'}, {kind: 'show-in-files'}, {kind: 'show-all-windows'},
        {kind: 'hide'}, {kind: 'quit'}, {kind: 'open'}, {kind: 'open-trash'}, {kind: 'empty-trash'},
        {kind: 'show-app-grid'},
    ];

    test('Open and an action launch a stopped app; nothing else does', () => {
        const launching = all.filter(c => commandLaunches(c, 'stopped')).map(c => c.kind);
        assert.deepEqual(launching, ['launch-action', 'open']);
    });

    test('nothing launches an app that is starting or running', () => {
        for (const state of ['starting', 'running'] as const) {
            assert.deepEqual(all.filter(c => commandLaunches(c, state)), [], state);
        }
    });

    test('what opens a window closes the overview after it: an action, Open, Show in Files, the Trash\'s Open', () => {
        assert.deepEqual(all.filter(commandClosesOverview).map(c => c.kind),
            ['launch-action', 'show-in-files', 'open', 'open-trash']);
    });

    test('the rest leave the overview as it is (a picked window closes it itself)', () => {
        for (const kind of ['activate-window', 'toggle-keep', 'toggle-login', 'show-all-windows', 'hide', 'quit',
            'empty-trash', 'show-app-grid']) {
            assert.equal(commandClosesOverview(all.find(c => c.kind === kind)!), false, kind);
        }
    });
});
