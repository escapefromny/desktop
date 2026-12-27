// The Applications stack as plain data: which installed apps it holds
// (id readable, should show, known to the app system, each id once), their
// order by name only (both orders, numbers by value, case and accents
// ignored, ties by id), what its tile draws (the folder with the glyph, or
// the pile of the first apps) and what activating one of its apps does.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {
    APPLICATIONS_FOLDER_ICON, APPLICATIONS_GLYPH_ICON, APPLICATIONS_NAME, appComparator, applicationsChange,
    applicationsStep, applicationsTileContent, arrangeApps, glyphRect, type InstalledPort, pickInstalled, stackAppAction,
} from '../src/dock/stacks/apps-model.js';
import {type ClickEffects, performClick} from '../src/dock/click.js';
import {plainNameCompare} from '../src/dock/stacks/sort.js';
import {STACK_APPS_GLYPH_DROP, STACK_APPS_GLYPH_SCALE, STACK_PILE_ITEMS} from '../src/dock/tuning.js';

interface Info {
    id: string | null | Error;
    show: boolean | Error;
}

const port = (known: ReadonlySet<string>): InstalledPort<Info, string> => ({
    id: info => {
        if (info.id instanceof Error) throw info.id;
        return info.id;
    },
    shouldShow: info => {
        if (info.show instanceof Error) throw info.show;
        return info.show;
    },
    lookup: id => (known.has(id) ? `app:${id}` : null),
});

const app = (id: string, displayName: string) => ({id, displayName});
const ids = (list: readonly {id: string}[]) => list.map(a => a.id).join();

describe('Applications stack: the installed apps it holds', () => {
    const known = new Set(['a.desktop', 'b.desktop', 'c.desktop', 'd.desktop']);

    test('apps that should show and the app system knows, in the app system\'s order, with their app', () => {
        const got = pickInstalled<Info, string>([
            {id: 'b.desktop', show: true}, {id: 'a.desktop', show: true}, {id: 'c.desktop', show: true},
        ], port(known));
        assert.deepEqual(got, [
            {id: 'b.desktop', app: 'app:b.desktop'}, {id: 'a.desktop', app: 'app:a.desktop'},
            {id: 'c.desktop', app: 'app:c.desktop'},
        ]);
    });

    test('an entry whose id throws is skipped, the rest kept (as the app grid does)', () => {
        const got = pickInstalled<Info, string>([
            {id: new Error('broken'), show: true}, {id: 'a.desktop', show: true},
        ], port(known));
        assert.equal(ids(got), 'a.desktop');
    });

    test('an entry with no id or an empty one is skipped', () => {
        assert.equal(ids(pickInstalled<Info, string>([{id: null, show: true}, {id: '', show: true},
            {id: 'd.desktop', show: true}], port(known))), 'd.desktop');
    });

    test('an app that should not show (NoDisplay, OnlyShowIn elsewhere) is left out', () => {
        assert.equal(ids(pickInstalled<Info, string>([{id: 'a.desktop', show: false}, {id: 'b.desktop', show: true}],
            port(known))), 'b.desktop');
    });

    test('should_show throwing leaves the entry out', () => {
        assert.equal(ids(pickInstalled<Info, string>([{id: 'a.desktop', show: new Error('x')}, {id: 'b.desktop', show: true}],
            port(known))), 'b.desktop');
    });

    test('an id the app system does not know is left out', () => {
        assert.equal(ids(pickInstalled<Info, string>([{id: 'gone.desktop', show: true}, {id: 'c.desktop', show: true}],
            port(known))), 'c.desktop');
    });

    test('an id seen twice is held once, the first that qualifies', () => {
        const got = pickInstalled<Info, string>([
            {id: 'a.desktop', show: false}, {id: 'a.desktop', show: true}, {id: 'b.desktop', show: true},
            {id: 'a.desktop', show: true}, {id: 'b.desktop', show: true},
        ], port(known));
        assert.equal(ids(got), 'a.desktop,b.desktop');
    });

    test('nothing installed holds nothing', () => {
        assert.deepEqual(pickInstalled<Info, string>([], port(known)), []);
    });
});

describe('Applications stack: order by name only', () => {
    const apps = [
        app('z.desktop', 'zed'), app('t10.desktop', 'Tool 10'), app('a.desktop', 'Écho'), app('t2.desktop', 'Tool 2'),
        app('b.desktop', 'apple'), app('c.desktop', 'Banana'),
    ];

    test('Ascending: A to Z, case and accents ignored, numbers by value', () => {
        assert.equal(arrangeApps(apps, 'ascending').map(a => a.displayName).join(),
            'apple,Banana,Écho,Tool 2,Tool 10,zed');
    });

    test('Descending is exactly Ascending reversed', () => {
        assert.deepEqual(arrangeApps(apps, 'descending'), arrangeApps(apps, 'ascending').reverse());
    });

    test('the same name twice: by id, so the order is total and stable', () => {
        const twins = [app('y.desktop', 'Files'), app('x.desktop', 'files'), app('w.desktop', 'Files')];
        assert.equal(ids(arrangeApps(twins, 'ascending')), 'w.desktop,x.desktop,y.desktop');
        assert.equal(ids(arrangeApps(twins, 'descending')), 'y.desktop,x.desktop,w.desktop');
    });

    test('every input order gives the same result', () => {
        const want = ids(arrangeApps(apps, 'ascending'));
        for (let i = 0; i < apps.length; i++) {
            const rotated = [...apps.slice(i), ...apps.slice(0, i)];
            assert.equal(ids(arrangeApps(rotated, 'ascending')), want);
            assert.equal(ids(arrangeApps([...rotated].reverse(), 'ascending')), want);
        }
    });

    test('a new array; the input is not changed', () => {
        const before = ids(apps);
        const out = arrangeApps(apps, 'ascending');
        assert.notEqual(out, apps);
        assert.equal(ids(apps), before);
    });

    test('the default comparison is the stacks\' collator; it can be swapped', () => {
        const collator = new Intl.Collator(undefined, {numeric: true, sensitivity: 'base'});
        assert.deepEqual(arrangeApps(apps, 'ascending'), arrangeApps(apps, 'ascending', collator.compare));
        const ascii = [app('b', 'b'), app('a', 'B'), app('c', 'a')];
        assert.equal(ids(arrangeApps(ascii, 'ascending', plainNameCompare)), 'c,a,b');
        const byLength = (x: string, y: string) => x.length - y.length;
        assert.equal(arrangeApps(apps, 'ascending', byLength)[0].displayName, 'zed');
    });

    test('the comparator: zero only for the same app, antisymmetric', () => {
        const cmp = appComparator('ascending');
        for (const a of apps) {
            for (const b of apps) {
                if (a === b) assert.equal(cmp(a, b), 0);
                else {
                    assert.notEqual(cmp(a, b), 0);
                    assert.equal(Math.sign(cmp(a, b)), -Math.sign(cmp(b, a)));
                }
            }
        }
    });
});

describe('Applications stack: its tile', () => {
    const list = ['a', 'b', 'c', 'd', 'e'];

    test('Display as Folder: the folder, whatever the apps', () => {
        assert.deepEqual(applicationsTileContent('folder', list), {kind: 'folder'});
        assert.deepEqual(applicationsTileContent('folder', []), {kind: 'folder'});
    });

    test('Display as Stack: the first three apps in the stack\'s order', () => {
        assert.equal(STACK_PILE_ITEMS, 3);
        assert.deepEqual(applicationsTileContent('stack', list), {kind: 'pile', items: ['a', 'b', 'c']});
        assert.deepEqual(applicationsTileContent('stack', ['a', 'b']), {kind: 'pile', items: ['a', 'b']});
        assert.deepEqual(applicationsTileContent('stack', list, 4), {kind: 'pile', items: ['a', 'b', 'c', 'd']});
    });

    test('Display as Stack with no apps: the folder (an empty pile is invisible)', () => {
        assert.deepEqual(applicationsTileContent('stack', []), {kind: 'folder'});
    });

    test('names and icons: "Applications", the themed folder with the app-grid glyph', () => {
        assert.equal(APPLICATIONS_NAME, 'Applications');
        assert.equal(APPLICATIONS_FOLDER_ICON, 'folder');
        assert.equal(APPLICATIONS_GLYPH_ICON, 'view-app-grid-symbolic');
    });

    test('the glyph: inside the tile, centred across, below the middle, smaller than the folder', () => {
        for (const box of [16, 32, 48, 64, 96, 128, 160]) {
            const r = glyphRect(box);
            assert.ok(r.size > 0 && r.size < box / 2, `${box}: size ${r.size}`);
            assert.equal(r.size, Math.round(box * STACK_APPS_GLYPH_SCALE));
            assert.ok(Math.abs(r.x + r.size / 2 - box / 2) <= 0.5, `${box}: x ${r.x}`);
            assert.ok(r.y + r.size / 2 > box / 2, `${box}: centre ${r.y + r.size / 2} not below ${box / 2}`);
            assert.ok(r.x >= 0 && r.y >= 0 && r.x + r.size <= box && r.y + r.size <= box, `${box}: ${JSON.stringify(r)}`);
        }
        assert.ok(STACK_APPS_GLYPH_DROP > 0);
    });

    test('the glyph with no tile size: nothing', () => {
        assert.deepEqual(glyphRect(0), {x: 0, y: 0, size: 0});
        assert.deepEqual(glyphRect(Number.NaN), {x: 0, y: 0, size: 0});
    });
});

describe('Applications stack: activating an app', () => {
    const run = (state: 'stopped' | 'starting' | 'running') => {
        const calls: string[] = [];
        const effects: ClickEffects = {
            activateApp: () => calls.push('activate'),
            activateWindow: () => calls.push('window'),
            showAppGrid: () => calls.push('grid'),
            hideOverview: () => calls.push('hide-overview'),
            openTrash: () => calls.push('trash'),
            launched: () => calls.push('launched'),
        };
        performClick(stackAppAction(state), effects);
        return calls.join();
    };

    test('a stopped app launches as a dock click on a stopped app does: activate, overview closed, bounce', () => {
        assert.deepEqual(stackAppAction('stopped'), {kind: 'launch'});
        assert.equal(run('stopped'), 'activate,hide-overview,launched');
    });

    test('a running or starting app is activated (its window raised), the overview closed, no new bounce', () => {
        for (const state of ['running', 'starting'] as const) {
            assert.deepEqual(stackAppAction(state), {kind: 'activate'});
            assert.equal(run(state), 'activate,hide-overview');
        }
    });
});

describe('Applications stack: its switch and keys, live', () => {
    test('the switch: on makes it (once), off drops it, off with none made does nothing', () => {
        assert.equal(applicationsStep(false, true), 'make');
        assert.equal(applicationsStep(true, true), 'keep');
        assert.equal(applicationsStep(true, false), 'drop');
        assert.equal(applicationsStep(false, false), 'none');
    });

    const base = {order: 'ascending', display: 'folder', view: 'grid'} as const;

    test('a new Order re-sorts; Display and View only redraw; the same keys change nothing', () => {
        assert.deepEqual(applicationsChange(base, {...base, order: 'descending'}), {resort: true, changed: true});
        assert.deepEqual(applicationsChange(base, {...base, display: 'stack'}), {resort: false, changed: true});
        assert.deepEqual(applicationsChange(base, {...base, view: 'fan'}), {resort: false, changed: true});
        assert.deepEqual(applicationsChange(base, {...base}), {resort: false, changed: false});
    });
});
