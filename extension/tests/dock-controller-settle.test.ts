// The controller holds a new running app's tile until it settles
// (RUNNING_SETTLE_MS) when the env has a timer, and looks again when it will
// have; without a timer, apps show at once (the other controller tests).

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {DockController} from '../src/dock/controller.js';
import {RUNNING_SETTLE_MS} from '../src/dock/tuning.js';
import {FakeEnv, RecordingView} from './dock-fakes.js';

class FakeTimer {
    time = 0;
    pending: {at: number; callback: () => void; cancelled: boolean}[] = [];
    cancels = 0;

    now(): number {
        return this.time;
    }

    later(ms: number, callback: () => void): () => void {
        const entry = {at: this.time + ms, callback, cancelled: false};
        this.pending.push(entry);
        return () => {
            if (!entry.cancelled) this.cancels++;
            entry.cancelled = true;
        };
    }

    /** Moves the clock on, running each timer that comes due. */
    advance(ms: number): void {
        this.time += ms;
        for (;;) {
            const due = this.pending.find(e => !e.cancelled && e.at <= this.time);
            if (!due) return;
            due.cancelled = true;
            due.callback();
        }
    }

    get live(): number {
        return this.pending.filter(e => !e.cancelled).length;
    }
}

function setup() {
    const env = new FakeEnv();
    const timer = new FakeTimer();
    env.timer = timer;
    const view = new RecordingView();
    const ctl = new DockController(env, view, () => {});
    return {env, timer, view, ctl};
}

const keys = (view: RecordingView) => view.last.items.map(i => i.key);

describe('dock controller: running apps settle', () => {
    test('apps running at start show at once', () => {
        const {env, timer, view, ctl} = setup();
        env.facts = {favorites: ['f'], running: ['r']};
        ctl.start();
        assert.deepEqual(keys(view), ['show-apps', 'app:f', 'app:r', 'separator:trash', 'trash']);
        assert.equal(timer.live, 0);
    });

    test('a new app shows after the settle time, by the timer alone', () => {
        const {env, timer, view, ctl} = setup();
        ctl.start();
        env.appsChanged({favorites: [], running: ['new']});
        assert.deepEqual(keys(view), ['show-apps', 'separator:trash', 'trash']);
        assert.equal(timer.live, 1);
        timer.advance(RUNNING_SETTLE_MS - 1);
        assert.deepEqual(keys(view), ['show-apps', 'separator:trash', 'trash']);
        timer.advance(1);
        assert.deepEqual(keys(view), ['show-apps', 'app:new', 'separator:trash', 'trash']);
        assert.equal(timer.live, 0);
    });

    test('the login flash: an app that closes within a frame never moves the dock', () => {
        const {env, timer, view, ctl} = setup();
        env.facts = {favorites: ['f'], running: []};
        ctl.start();
        const before = keys(view);
        env.appsChanged({favorites: ['f'], running: ['flash']});
        timer.advance(33);
        env.appsChanged({favorites: ['f'], running: []});
        timer.advance(1000);
        for (const shown of view.shown) assert.deepEqual(shown.items.map(i => i.key), before);
        assert.equal(timer.live, 0);
    });

    test('a pinned app\'s running dot is not held back', () => {
        const {env, view, ctl} = setup();
        env.facts = {favorites: ['f'], running: []};
        ctl.start();
        env.appsChanged({favorites: ['f'], running: ['f']});
        const f = view.last.items.find(i => i.key === 'app:f');
        assert.equal(f?.kind === 'app' && f.running, true);
    });

    test('each look replaces the timer; stop cancels it', () => {
        const {env, timer, ctl} = setup();
        ctl.start();
        env.appsChanged({favorites: [], running: ['a']});
        env.appsChanged({favorites: [], running: ['a', 'b']});
        assert.equal(timer.live, 1);
        ctl.stop();
        assert.equal(timer.live, 0);
        timer.advance(10_000);
    });
});
