import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {appClickAction, clickAction, nextWindow, performClick, type AppClickFacts, type ClickAction} from '../src/dock/click.js';
import type {DockItem} from '../src/dock/model.js';

const facts = (over: Partial<AppClickFacts>): AppClickFacts => ({
    state: 'running', focused: false, windows: [], focusedWindow: null, ...over,
});
const APP: DockItem = {kind: 'app', key: 'app:a', appId: 'a', pinned: true, running: true};
const never = () => {
    throw new Error('app facts asked for a non-app item');
};

describe('dock click: apps', () => {
    test('a stopped app launches', () => {
        assert.deepEqual(appClickAction(facts({state: 'stopped'})), {kind: 'launch'});
    });

    test('a stopped app launches even if the facts claim focus', () => {
        assert.deepEqual(appClickAction(facts({state: 'stopped', focused: true, windows: [1]})), {kind: 'launch'});
    });

    test('a running app that is not focused is activated', () => {
        assert.deepEqual(appClickAction(facts({windows: [1, 2]})), {kind: 'activate'});
    });

    test('a starting app is activated', () => {
        assert.deepEqual(appClickAction(facts({state: 'starting', focused: true})), {kind: 'activate'});
    });

    test('a focused app with no normal windows is activated', () => {
        assert.deepEqual(appClickAction(facts({focused: true, windows: []})), {kind: 'activate'});
    });

    test('focused with one window does nothing (macOS)', () => {
        assert.deepEqual(appClickAction(facts({focused: true, windows: [7], focusedWindow: 7})), {kind: 'none'});
    });

    test('focused with one window but focus on none of its normal windows does nothing', () => {
        assert.deepEqual(appClickAction(facts({focused: true, windows: [7], focusedWindow: null})), {kind: 'none'});
    });

    test('focused with several windows cycles to the next in creation order', () => {
        assert.deepEqual(appClickAction(facts({focused: true, windows: [30, 10, 20], focusedWindow: 10})),
            {kind: 'focus-window', window: 20});
        assert.deepEqual(appClickAction(facts({focused: true, windows: [30, 10, 20], focusedWindow: 20})),
            {kind: 'focus-window', window: 30});
    });

    test('cycling wraps from the newest window to the oldest', () => {
        assert.deepEqual(appClickAction(facts({focused: true, windows: [10, 20, 30], focusedWindow: 30})),
            {kind: 'focus-window', window: 10});
    });

    test('focused with several windows but none of them focused goes to the oldest', () => {
        assert.deepEqual(appClickAction(facts({focused: true, windows: [20, 10], focusedWindow: null})),
            {kind: 'focus-window', window: 10});
    });
});

describe('dock click: nextWindow', () => {
    test('empty gives null', () => {
        assert.equal(nextWindow([], null), null);
        assert.equal(nextWindow([], 3), null);
    });

    test('an unknown focused id gives the oldest', () => {
        assert.equal(nextWindow([5, 2], 9), 2);
    });

    test('does not reorder the caller\'s array', () => {
        const ws = [3, 1, 2];
        nextWindow(ws, 1);
        assert.deepEqual(ws, [3, 1, 2]);
    });

    test('three clicks visit every window and return', () => {
        let at: number | null = 1;
        const seen: number[] = [];
        for (let i = 0; i < 3; i++) {
            at = nextWindow([1, 2, 3], at);
            seen.push(at!);
        }
        assert.deepEqual(seen, [2, 3, 1]);
    });
});

describe('dock click: items', () => {
    test('Show Apps goes to the app grid, in the overview too (what it does there is showAppsStep\'s)', () => {
        assert.deepEqual(clickAction({kind: 'show-apps', key: 'show-apps'}, false, never), {kind: 'show-app-grid'});
        assert.deepEqual(clickAction({kind: 'show-apps', key: 'show-apps'}, true, never), {kind: 'show-app-grid'});
    });

    test('Trash opens trash:///', () => {
        assert.deepEqual(clickAction({kind: 'trash', key: 'trash'}, false, never), {kind: 'open-trash'});
    });

    test('a separator does nothing', () => {
        assert.deepEqual(clickAction({kind: 'separator', key: 'separator:trash'}, false, never), {kind: 'none'});
    });

    test('an app item asks for that app\'s facts', () => {
        const asked: string[] = [];
        const action = clickAction(APP, false, id => {
            asked.push(id);
            return facts({state: 'stopped'});
        });
        assert.deepEqual(asked, ['a']);
        assert.deepEqual(action, {kind: 'launch'});
    });
});

describe('dock click: in the overview', () => {
    test('the focused app with one window is activated instead of doing nothing', () => {
        const one = () => facts({focused: true, windows: [4], focusedWindow: 4});
        assert.deepEqual(clickAction(APP, false, one), {kind: 'none'});
        assert.deepEqual(clickAction(APP, true, one), {kind: 'activate'});
    });

    test('other app actions are the same in and out of the overview', () => {
        const cases = [
            facts({state: 'stopped'}),
            facts({windows: [1, 2]}),
            facts({focused: true, windows: [1, 2], focusedWindow: 1}),
        ];
        for (const f of cases) assert.deepEqual(clickAction(APP, true, () => f), clickAction(APP, false, () => f));
    });

    test('a separator still does nothing', () => {
        assert.deepEqual(clickAction({kind: 'separator', key: 'separator:trash'}, true, never), {kind: 'none'});
    });
});

describe('dock click: carrying it out', () => {
    /** The effect calls `action` makes, in order. */
    const calls = (action: ClickAction) => {
        const seen: string[] = [];
        performClick(action, {
            activateApp: () => seen.push('activateApp'),
            activateWindow: id => seen.push(`activateWindow ${id}`),
            showAppGrid: () => seen.push('showAppGrid'),
            hideOverview: () => seen.push('hideOverview'),
            openTrash: () => seen.push('openTrash'),
            launched: () => seen.push('launched'),
        });
        return seen;
    };

    test('launching activates the app, then closes the overview (as the shell\'s app icons)', () => {
        assert.deepEqual(calls({kind: 'launch'}), ['activateApp', 'hideOverview', 'launched']);
    });

    test('only a launch reports a launch (for the opening bounce)', () => {
        const kinds: ClickAction[] = [{kind: 'activate'}, {kind: 'focus-window', window: 1},
            {kind: 'show-app-grid'}, {kind: 'open-trash'}, {kind: 'none'}];
        for (const action of kinds) assert.ok(!calls(action).includes('launched'), action.kind);
        assert.equal(calls({kind: 'launch'}).filter(c => c === 'launched').length, 1);
    });

    test('activating activates the app, then closes the overview', () => {
        assert.deepEqual(calls({kind: 'activate'}), ['activateApp', 'hideOverview']);
    });

    test('cycling goes through the shell\'s activateWindow (which closes the overview itself)', () => {
        assert.deepEqual(calls({kind: 'focus-window', window: 7}), ['activateWindow 7']);
    });

    test('Show Apps opens the grid and nothing else', () => {
        assert.deepEqual(calls({kind: 'show-app-grid'}), ['showAppGrid']);
    });

    test('Trash opens its window, then closes the overview', () => {
        assert.deepEqual(calls({kind: 'open-trash'}), ['openTrash', 'hideOverview']);
    });

    test('nothing does nothing', () => {
        assert.deepEqual(calls({kind: 'none'}), []);
    });
});
