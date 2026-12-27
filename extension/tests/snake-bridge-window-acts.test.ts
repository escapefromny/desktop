// Shell-side window actions, window facts, Hide Others, and Quit.

import assert from 'node:assert/strict';
import {describe, test} from 'node:test';

import {
    otherAppWindows,
    performWindowAct,
    readWindowFacts,
    requestQuit,
    type WindowAct,
} from '../src/snake-bridge/window-acts.js';
import {APP_STATE, FakeApp, FakeWin, FakeWinEnv, WINDOW_TYPE} from './fakes.js';

function run(act: WindowAct, setup: (w: FakeWin) => void = () => {}) {
    const win = new FakeWin('focused');
    setup(win);
    const other = new FakeWin('other');
    const env = new FakeWinEnv([win, other]);
    performWindowAct(act, win, env);
    return {win, other, env};
}

function desk(own: FakeWin[], others: FakeWin[], apps: [FakeWin, FakeApp][] = []) {
    const env = new FakeWinEnv(own);
    env.all = [...others.slice(0, 1), ...own, ...others.slice(1)];
    for (const [w, app] of apps) env.apps.set(w, app);
    return env;
}

const ids = (wins: {name: string}[]) => wins.map(w => w.name);

describe('performWindowAct on the focused window', () => {
    test('minimize and close-window', () => {
        assert.deepEqual(run({kind: 'minimize'}).win.calls, ['minimize']);
        const closed = run({kind: 'close-window'});
        assert.deepEqual([closed.win.calls, closed.other.calls], [['delete 1234'], []]);
    });

    test('maximize, above, sticky, and fullscreen toggle on current state', () => {
        assert.deepEqual(run({kind: 'toggle-maximize'}).win.calls, ['maximize']);
        assert.deepEqual(run({kind: 'toggle-maximize'}, w => { w.maximized = true; }).win.calls, ['unmaximize']);
        assert.deepEqual(run({kind: 'toggle-above'}).win.calls, ['make_above']);
        assert.deepEqual(run({kind: 'toggle-above'}, w => { w.above = true; }).win.calls, ['unmake_above']);
        assert.deepEqual(run({kind: 'toggle-sticky'}).win.calls, ['stick']);
        assert.deepEqual(run({kind: 'toggle-sticky'}, w => { w.sticky = true; }).win.calls, ['unstick']);
        assert.deepEqual(run({kind: 'toggle-fullscreen'}).win.calls, ['make_fullscreen']);
        assert.deepEqual(run({kind: 'toggle-fullscreen'}, w => { w.fullscreen = true; }).win.calls, ['unmake_fullscreen']);
    });

    test('move to a workspace moves and follows; missing workspace does nothing', () => {
        const {win, env} = run({kind: 'workspace', index: 1});
        assert.deepEqual(win.calls, ['change_workspace 1']);
        assert.deepEqual(env.activated, ['ws 1 at 1234']);

        const missing = run({kind: 'workspace', index: 7});
        assert.deepEqual(missing.win.calls, []);
        assert.deepEqual(missing.env.activated, []);
    });

    test('move to monitor and leaves sibling windows untouched', () => {
        assert.deepEqual(run({kind: 'monitor', index: 1}).win.calls, ['move_to_monitor 1']);
        assert.deepEqual(run({kind: 'minimize'}).other.calls, []);
    });
});

describe('performWindowAct on all app windows', () => {
    test('hide minimizes every window', () => {
        const {win, other} = run({kind: 'hide-app'});
        assert.deepEqual([win.calls, other.calls], [['minimize'], ['minimize']]);
    });

    test('show all unminimizes and raises every window', () => {
        const {win, other} = run({kind: 'show-all'});
        assert.deepEqual([win.calls, other.calls], [['unminimize', 'activate 1234'], ['unminimize', 'activate 1234']]);
    });

    test('quit closes every window when no app is tracked for the window', () => {
        const {win, other} = run({kind: 'quit-app'});
        assert.deepEqual([win.calls, other.calls], [['delete 1234'], ['delete 1234']]);
    });
});

describe('readWindowFacts', () => {
    test('reads the window state and the shell counts', () => {
        const w = new FakeWin();
        w.maximized = true;
        w.above = true;
        w.workspace = 2;
        w.monitor = 1;
        assert.deepEqual(readWindowFacts(w, 3, 2), {
            maximized: true, above: true, sticky: false, fullscreen: false,
            workspaceCount: 3, workspaceIndex: 2, monitorCount: 2, monitorIndex: 1,
        });
    });

    test('a window on no single workspace has no workspace index', () => {
        const w = new FakeWin();
        w.workspace = null;
        assert.equal(readWindowFacts(w, 2, 1).workspaceIndex, null);
    });
});

describe('hide-others', () => {
    test('every normal window of every other app, on every workspace', () => {
        const focused = new FakeWin('focused');
        const sibling = new FakeWin('sibling');
        const a = new FakeWin('a');
        const b = new FakeWin('b');
        b.workspace = 3;
        assert.deepEqual(ids(otherAppWindows(focused, desk([focused, sibling], [a, b])) as FakeWin[]), ['a', 'b']);
    });

    test('leaves skip-taskbar, attached modal, override-redirect, unminimizable and non-normal windows alone', () => {
        const focused = new FakeWin('focused');
        const make = (name: string, set: (w: FakeWin) => void) => {
            const w = new FakeWin(name);
            set(w);
            return w;
        };
        const others = [
            make('normal', () => {}),
            make('skip-taskbar', w => { w.skipTaskbar = true; }),
            make('attached', w => { w.attachedDialog = true; }),
            make('override-redirect', w => { w.overrideRedirect = true; }),
            make('no-minimize', w => { w.canMinimize = false; }),
            make('dialog', w => { w.type = WINDOW_TYPE.DIALOG; }),
            make('modal', w => { w.type = WINDOW_TYPE.MODAL_DIALOG; }),
            make('utility', w => { w.type = WINDOW_TYPE.UTILITY; }),
            make('splash', w => { w.type = WINDOW_TYPE.SPLASHSCREEN; }),
        ];
        assert.deepEqual(ids(otherAppWindows(focused, desk([focused], others)) as FakeWin[]), ['normal']);
    });

    test('keeps focused app windows matched by Shell.App identity without reading window-backed accessors', () => {
        const focused = new FakeWin('focused');
        const app = new FakeApp();
        const sameApp = new FakeWin('same-app');
        const other = new FakeWin('other');
        const env = desk([focused], [sameApp, other], [[focused, app], [sameApp, app], [other, new FakeApp()]]);
        assert.deepEqual(ids(otherAppWindows(focused, env) as FakeWin[]), ['other']);

        const wbFocused = new FakeWin('wb-focused');
        const own = new FakeApp(true);
        const otherBacked = new FakeWin('other-wb');
        const wbEnv = desk([wbFocused], [otherBacked], [[wbFocused, own], [otherBacked, new FakeApp(true)]]);
        assert.deepEqual(ids(otherAppWindows(wbFocused, wbEnv) as FakeWin[]), ['other-wb']);
        assert.deepEqual(own.calls, []);
    });

    test('performWindowAct minimizes only other normal app windows', () => {
        const focused = new FakeWin('focused');
        const sibling = new FakeWin('sibling');
        const a = new FakeWin('a');
        const dialog = new FakeWin('dialog');
        dialog.type = WINDOW_TYPE.DIALOG;
        const env = desk([focused, sibling], [a, dialog]);
        performWindowAct({kind: 'hide-others'}, focused, env);
        assert.deepEqual([focused.calls, sibling.calls, a.calls, dialog.calls], [[], [], ['minimize'], []]);
    });
});

describe('requestQuit and quit-app', () => {
    const env = {runningAppState: APP_STATE.RUNNING};

    test('asks running non-window-backed apps only', () => {
        const app = new FakeApp();
        assert.equal(requestQuit(app, env), true);
        assert.deepEqual(app.calls, ['request_quit']);

        assert.equal(requestQuit(new FakeApp(false, APP_STATE.RUNNING, false), env), false);
        assert.equal(requestQuit(new FakeApp(true), env), false);
        assert.equal(requestQuit(new FakeApp(false, APP_STATE.STARTING), env), false);
        assert.equal(requestQuit(new FakeApp(false, APP_STATE.STOPPED), env), false);
        assert.equal(requestQuit(null, env), false);
    });

    test('quit-app delegates to request_quit when supported and otherwise closes all app windows', () => {
        const quit = (app: FakeApp | null) => {
            const focused = new FakeWin('focused');
            const sibling = new FakeWin('sibling');
            const winEnv = new FakeWinEnv([focused, sibling]);
            if (app) winEnv.apps.set(focused, app);
            performWindowAct({kind: 'quit-app'}, focused, winEnv);
            return [focused.calls, sibling.calls];
        };

        const ok = new FakeApp();
        assert.deepEqual(quit(ok), [[], []]);
        assert.deepEqual(ok.calls, ['request_quit']);

        assert.deepEqual(quit(new FakeApp(false, APP_STATE.RUNNING, false)), [['delete 1234'], ['delete 1234']]);
        assert.deepEqual(quit(new FakeApp(true)), [['delete 1234'], ['delete 1234']]);
        assert.deepEqual(quit(new FakeApp(false, APP_STATE.STARTING)), [['delete 1234'], ['delete 1234']]);
        assert.deepEqual(quit(null), [['delete 1234'], ['delete 1234']]);
    });
});
