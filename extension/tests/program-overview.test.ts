import assert from 'node:assert/strict';
import {test} from 'node:test';

import {OverviewPointer, sharedGrab, type Grab, type SharedGrab} from '../src/program/overview-rules.js';

const PRESSED = 1 << 8;

/** The stage: windows get input only while nothing has a grab. */
class Stage {
    readonly grabs = new Set<Grab>();
    readonly own = this.grab();
    modals = 1;

    grab(): Grab {
        const grab = {dismiss: () => void this.grabs.delete(grab)};
        this.grabs.add(grab);
        return grab;
    }

    get windowsHaveInput(): boolean {
        return this.grabs.size === 0;
    }

    program(shared: SharedGrab): OverviewPointer {
        return new OverviewPointer({shared, overviewGrab: () => this.own, grab: () => this.grab(), modals: () => this.modals});
    }
}

function one() {
    const stage = new Stage();
    return {stage, bar: stage.program(sharedGrab({}))};
}

test('windows have input only while the pointer is on one of ours', () => {
    const {stage, bar} = one();
    assert.equal(bar.follow(0, false), false);
    assert.ok(!stage.windowsHaveInput && !bar.touched);
    assert.ok(bar.follow(0, true) && bar.out && stage.windowsHaveInput);
    assert.equal(bar.follow(0, true), false, 'nothing new');
    assert.ok(bar.follow(0, false) && !stage.windowsHaveInput);
    assert.ok(bar.follow(0, true) && stage.windowsHaveInput, 'and again, although the first grab is long gone');
});

test('nothing changes under a press, or under a dialog', () => {
    const {stage, bar} = one();
    bar.follow(PRESSED, true);
    assert.ok(!bar.out);
    stage.modals = 2;
    bar.follow(0, true);
    assert.ok(!bar.out);
    stage.modals = 1;
    bar.follow(0, true);
    bar.follow(PRESSED, false);
    assert.ok(bar.out, 'a drag that began on it');
});

test('two programs hand the pointer to each other, in either order', () => {
    const stage = new Stage();
    const shell = {};
    const [bar, dock] = [stage.program(sharedGrab(shell)), stage.program(sharedGrab(shell))];
    for (const order of [[bar, dock], [dock, bar]]) {
        for (const now of [dock, bar, dock, bar]) {
            for (const p of order) p.follow(0, p === now);
            assert.ok(stage.windowsHaveInput && now.out);
        }
        for (const p of order) p.follow(0, false);
        assert.equal(stage.grabs.size, 1, 'one stands in, not one each');
    }
});

test('after the overview nothing is left', () => {
    const {stage, bar} = one();
    bar.follow(0, true);
    bar.follow(0, false);
    bar.end();
    assert.equal(stage.grabs.size, 0);
    assert.ok(!bar.out && !bar.touched);
    bar.end();
    bar.leave();
    assert.equal(stage.grabs.size, 0);
});

test('an untouched peer detaching leaves the other peer stand-in grab and holder intact', () => {
    const stage = new Stage();
    const shared = sharedGrab({});
    const [bar, dock] = [stage.program(shared), stage.program(shared)];

    // bar touches the overview and leaves so shared.standIn holds the overview's place.
    bar.follow(0, true);
    bar.follow(0, false);
    const standIn = shared.standIn;
    assert.ok(standIn !== null);
    assert.equal(stage.grabs.size, 1);

    // Untouched dock detaches while overview stays open: standIn and holder survive.
    assert.equal(dock.detach(), false);
    assert.equal(shared.standIn, standIn);
    assert.equal(shared.holder, bar);
    assert.equal(stage.grabs.size, 1);

    // bar takes the pointer again (out === true), then untouched dock detaches again.
    bar.follow(0, true);
    assert.ok(bar.out && stage.windowsHaveInput);
    assert.equal(dock.detach(), false);
    assert.equal(shared.holder, bar);

    // bar leaving still takes a stand-in grab cleanly.
    bar.follow(0, false);
    assert.ok(shared.standIn !== null && stage.grabs.size === 1);

    // A peer that DID touch the overview releases shared state and signals detach() === true.
    assert.equal(bar.detach(), true);
    assert.equal(shared.standIn, null);
    assert.equal(shared.holder, null);
    assert.equal(stage.grabs.size, 0);
    assert.ok(!bar.out && !bar.touched);
});
