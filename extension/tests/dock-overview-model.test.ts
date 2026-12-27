import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import type {DashPort, DashState} from '../src/dock/overview-model.js';
import {DashSpace, dashHeldElsewhere} from '../src/dock/overview-model.js';

/** A fake dash: records every write, the way Clutter sets its properties. */
class FakeDash implements DashPort {
    state: DashState;
    writes: string[] = [];
    /** Runs after each write (another dock reacting to the dash, as Ubuntu Dock's notify handlers do). */
    after: ((dash: FakeDash) => void) | null = null;

    constructor(state: DashState = {visible: true, height: null}) {
        this.state = {...state};
    }

    read(): DashState {
        return {...this.state};
    }

    setVisible(visible: boolean): void {
        this.writes.push(`visible=${visible}`);
        this.state.visible = visible;
        this.after?.(this);
    }

    setHeight(height: number | null): void {
        this.writes.push(`height=${height}`);
        this.state.height = height;
        this.after?.(this);
    }
}

/** Ubuntu Dock while it is on: keeps the dash hidden at 1 px whatever is written. */
const ubuntuDockOn = (dash: FakeDash) => {
    if (dash.state.visible) dash.state.visible = false;
    if (dash.state.height !== 1) dash.state.height = 1;
};

describe('dock overview: taking the dash\'s space and giving it back', () => {
    test('take hides the dash and fixes its height; give back restores it exactly (visible, no fixed height)', () => {
        const dash = new FakeDash();
        const space = new DashSpace(dash);
        space.take(72);
        assert.deepEqual(dash.state, {visible: false, height: 72});
        assert.deepEqual(dash.writes, ['visible=false', 'height=72']);
        assert.equal(space.taken, true);
        space.giveBack();
        assert.deepEqual(dash.state, {visible: true, height: null});
        assert.equal(space.taken, false);
    });

    test('a dash that had its own fixed height and was hidden gets exactly that back', () => {
        const dash = new FakeDash({visible: false, height: 40});
        const space = new DashSpace(dash);
        space.take(0);
        assert.deepEqual(dash.state, {visible: false, height: 0});
        space.giveBack();
        assert.deepEqual(dash.state, {visible: false, height: 40});
    });

    test('taking again saves nothing new: a relayout (new height) still gives back the first state', () => {
        const dash = new FakeDash();
        const space = new DashSpace(dash);
        space.take(72);
        space.take(88);
        space.take(0);
        assert.deepEqual(dash.state, {visible: false, height: 0});
        space.giveBack();
        assert.deepEqual(dash.state, {visible: true, height: null});
    });

    test('the same height again writes nothing (a double enable, any refresh)', () => {
        const dash = new FakeDash();
        const space = new DashSpace(dash);
        space.take(72);
        const n = dash.writes.length;
        space.take(72);
        space.take(72);
        assert.equal(dash.writes.length, n);
    });

    test('give back twice, or with nothing taken, writes nothing', () => {
        const dash = new FakeDash({visible: true, height: 12});
        const space = new DashSpace(dash);
        space.giveBack();
        assert.deepEqual(dash.writes, []);
        space.take(50);
        space.giveBack();
        const n = dash.writes.length;
        space.giveBack();
        assert.equal(dash.writes.length, n);
        assert.deepEqual(dash.state, {visible: true, height: 12});
    });

    test('on, off, on, off (the dock switched twice): the dash ends as it started each time', () => {
        const dash = new FakeDash();
        const space = new DashSpace(dash);
        for (let i = 0; i < 2; i++) {
            space.take(72);
            assert.deepEqual(dash.state, {visible: false, height: 72});
            space.giveBack();
            assert.deepEqual(dash.state, {visible: true, height: null});
        }
    });

    test('a new space over a dash already taken by an old one that gave back: both start from the real state', () => {
        const dash = new FakeDash();
        const a = new DashSpace(dash);
        a.take(72);
        a.giveBack();
        const b = new DashSpace(dash);
        b.take(72);
        b.giveBack();
        assert.deepEqual(dash.state, {visible: true, height: null});
    });

    test('taken while Ubuntu Dock holds it, then Ubuntu Dock goes and shows it: the next take hides it again, and give back restores the shown dash', () => {
        const dash = new FakeDash({visible: false, height: 1});
        dash.after = ubuntuDockOn;
        const space = new DashSpace(dash);
        space.take(72);
        assert.deepEqual(dash.state, {visible: false, height: 1}, 'Ubuntu Dock keeps it at 1 px');
        dash.after = null;
        dash.state = {visible: true, height: null};
        space.take(72);
        assert.deepEqual(dash.state, {visible: false, height: 72});
        space.giveBack();
        assert.deepEqual(dash.state, {visible: true, height: null}, 'not Ubuntu Dock\'s old 1 px');
    });

    test('given back after Ubuntu Dock was turned on and took the dash: its state is left alone', () => {
        const dash = new FakeDash();
        const space = new DashSpace(dash);
        space.take(72);
        dash.state = {visible: false, height: 1};
        dash.after = ubuntuDockOn;
        const n = dash.writes.length;
        space.giveBack();
        assert.equal(dash.writes.length, n, 'nothing written over the other dock');
        assert.deepEqual(dash.state, {visible: false, height: 1});
    });

    test('given back after another dock showed it again: the shown dash is left as it is', () => {
        const dash = new FakeDash();
        const space = new DashSpace(dash);
        space.take(72);
        dash.state = {visible: true, height: null};
        space.giveBack();
        assert.deepEqual(dash.state, {visible: true, height: null});
    });
});

describe('dock overview: another dock holding the dash', () => {
    test('held from the start of its enable to the end of its disable (activating, active, deactivating)', () => {
        for (const state of [1, 7, 8]) assert.equal(dashHeldElsewhere([state]), true, `${state}`);
    });

    test('not held when it is off, failed, not loaded or not installed', () => {
        for (const state of [2, 3, 4, 5, 6, 99, undefined, null]) assert.equal(dashHeldElsewhere([state]), false, `${state}`);
        assert.equal(dashHeldElsewhere([]), false);
    });

    test('either dock holding it is enough', () => {
        assert.equal(dashHeldElsewhere([2, 1]), true);
        assert.equal(dashHeldElsewhere([undefined, 7]), true);
        assert.equal(dashHeldElsewhere([2, undefined]), false);
    });
});
