import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import type {AfterClosePort, OverviewPage, OverviewStep} from '../src/dock/overview-model.js';
import {AppGridAfterClose, showAllWindowsStep, showAppsStep} from '../src/dock/overview-model.js';

describe('dock overview: the Show Apps tile and Show All Windows', () => {
    const PAGES: OverviewPage[] = ['closed', 'closing', 'windows', 'apps'];

    test('Show Apps tile: closed opens the app grid, the window picker switches to it, the app grid closes the overview', () => {
        assert.deepEqual(showAppsStep('closed', true), {kind: 'show-apps'});
        assert.deepEqual(showAppsStep('windows', true), {kind: 'apps-button', checked: true});
        assert.deepEqual(showAppsStep('apps', true), {kind: 'hide'});
    });

    test('Show Apps tile and menu Open while the overview is closing: the app grid once the close ends', () => {
        assert.deepEqual(showAppsStep('closing', true), {kind: 'show-apps-after-close'});
        assert.deepEqual(showAppsStep('closing', false), {kind: 'show-apps-after-close'});
    });

    test('Show Apps menu Open: the same, but on the app grid it stays', () => {
        assert.deepEqual(showAppsStep('closed', false), {kind: 'show-apps'});
        assert.deepEqual(showAppsStep('windows', false), {kind: 'apps-button', checked: true});
        assert.deepEqual(showAppsStep('apps', false), {kind: 'none'});
    });

    test('Show All Windows: closed or closing opens the overview, the app grid switches to the window picker, the window picker stays', () => {
        assert.deepEqual(showAllWindowsStep('closed'), {kind: 'show'});
        assert.deepEqual(showAllWindowsStep('closing'), {kind: 'show'});
        assert.deepEqual(showAllWindowsStep('apps'), {kind: 'apps-button', checked: false});
        assert.deepEqual(showAllWindowsStep('windows'), {kind: 'none'});
    });

    test('never showApps() or show() while the overview is open (both are no-ops there)', () => {
        for (const page of ['windows', 'apps'] as const) {
            for (const step of [showAppsStep(page, true), showAppsStep(page, false), showAllWindowsStep(page)]) {
                assert.ok(step.kind !== 'show-apps' && step.kind !== 'show', `${page}: ${step.kind}`);
            }
        }
    });

    test('never showApps() while it is closing (the shell would reopen it on the window picker)', () => {
        for (const step of [showAppsStep('closing', true), showAppsStep('closing', false)]) {
            assert.notEqual(step.kind, 'show-apps');
        }
    });

    test('Show Apps always ends on the app grid or closed; Show All Windows always on the window picker', () => {
        const after = (page: OverviewPage, step: OverviewStep): OverviewPage => {
            switch (step.kind) {
            case 'none': return page;
            case 'show': return 'windows';
            case 'show-apps': return 'apps';
            case 'show-apps-after-close': return 'apps';
            case 'hide': return 'closed';
            case 'apps-button': return step.checked ? 'apps' : 'windows';
            }
        };
        for (const page of PAGES) {
            assert.equal(after(page, showAppsStep(page, false)), 'apps', page);
            assert.equal(after(page, showAppsStep(page, true)), page === 'apps' ? 'closed' : 'apps', page);
            assert.equal(after(page, showAllWindowsStep(page)), 'windows', page);
        }
    });
});

/** A fake overview: `hidden` handlers and main-loop calls are run by hand, with a log of what was done. */
function fakeOverview(initial: OverviewPage = 'closing') {
    const calls: string[] = [];
    const hidden = new Set<() => void>();
    const queued = new Set<() => void>();
    const state = {page: initial};
    const port: AfterClosePort = {
        onHidden: handler => {
            calls.push('connect');
            hidden.add(handler);
            return () => {
                calls.push('disconnect');
                assert.ok(hidden.delete(handler), 'disconnected once');
            };
        },
        later: run => {
            calls.push('later');
            queued.add(run);
            return () => {
                calls.push('cancel later');
                assert.ok(queued.delete(run), 'cancelled only while queued');
            };
        },
        page: () => state.page,
        showApps: () => {
            calls.push('showApps');
            state.page = 'apps';
        },
    };
    return {
        port, calls, state, hidden, queued,
        /** The overview emits `hidden` (its close animation ended). */
        emitHidden: () => {
            for (const h of [...hidden]) h();
        },
        /** The main loop runs what is queued. */
        idle: () => {
            const runs = [...queued];
            queued.clear();
            for (const r of runs) r();
        },
    };
}

describe('dock overview: Show Apps while the overview is closing (AppGridAfterClose)', () => {
    test('waits for hidden, then opens the app grid from the main loop, not inside the emission', () => {
        const o = fakeOverview();
        const a = new AppGridAfterClose(o.port);
        a.request();
        assert.deepEqual(o.calls, ['connect']);
        assert.equal(a.pending, true);
        o.state.page = 'closed';
        o.emitHidden();
        assert.deepEqual(o.calls, ['connect', 'disconnect', 'later'], 'nothing shown inside hidden');
        assert.equal(a.pending, true);
        o.idle();
        assert.deepEqual(o.calls, ['connect', 'disconnect', 'later', 'showApps']);
        assert.equal(o.state.page, 'apps');
        assert.equal(a.pending, false);
        assert.equal(o.hidden.size, 0);
        assert.equal(o.queued.size, 0);
    });

    test('opened again meanwhile (Super while it closed): left as it is', () => {
        for (const page of ['windows', 'apps', 'closing'] as const) {
            const o = fakeOverview();
            const a = new AppGridAfterClose(o.port);
            a.request();
            o.emitHidden();
            o.state.page = page;
            o.idle();
            assert.ok(!o.calls.includes('showApps'), page);
            assert.equal(a.pending, false, page);
        }
    });

    test('a second request while one waits adds nothing', () => {
        const o = fakeOverview();
        const a = new AppGridAfterClose(o.port);
        a.request();
        a.request();
        assert.deepEqual(o.calls, ['connect']);
        o.state.page = 'closed';
        o.emitHidden();
        a.request();
        o.idle();
        assert.deepEqual(o.calls.filter(c => c === 'showApps'), ['showApps'], 'opened once');
    });

    test('cancelled before hidden: the handler is released and nothing happens on hidden', () => {
        const o = fakeOverview();
        const a = new AppGridAfterClose(o.port);
        a.request();
        a.cancel();
        assert.deepEqual(o.calls, ['connect', 'disconnect']);
        assert.equal(a.pending, false);
        o.state.page = 'closed';
        o.emitHidden();
        o.idle();
        assert.deepEqual(o.calls, ['connect', 'disconnect']);
    });

    test('cancelled between hidden and the main loop: the queued call is dropped', () => {
        const o = fakeOverview();
        const a = new AppGridAfterClose(o.port);
        a.request();
        o.state.page = 'closed';
        o.emitHidden();
        a.cancel();
        assert.deepEqual(o.calls, ['connect', 'disconnect', 'later', 'cancel later']);
        assert.equal(o.queued.size, 0);
        o.idle();
        assert.ok(!o.calls.includes('showApps'));
    });

    test('cancelled after it ran, or with nothing requested: releases nothing twice', () => {
        const o = fakeOverview();
        const a = new AppGridAfterClose(o.port);
        a.cancel();
        a.request();
        o.state.page = 'closed';
        o.emitHidden();
        o.idle();
        a.cancel();
        assert.deepEqual(o.calls, ['connect', 'disconnect', 'later', 'showApps']);
    });

    test('can be requested again after it ran', () => {
        const o = fakeOverview();
        const a = new AppGridAfterClose(o.port);
        for (let round = 0; round < 2; round++) {
            o.state.page = 'closing';
            a.request();
            o.state.page = 'closed';
            o.emitHidden();
            o.idle();
        }
        assert.deepEqual(o.calls.filter(c => c === 'showApps').length, 2);
        assert.equal(o.hidden.size, 0);
    });
});
