// The dock in the overview: OverviewPointer + sharedGrab coordination with
// efny-menubar so both programs share GNOME Shell's overview stand-in grab
// without fighting, and guards on the two private shell members.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {type Grab, OverviewPointer, sharedGrab} from '../src/program/overview-rules.js';
import {overviewGrab, setDropTarget} from '../src/dock/private-api.js';
import {inside} from '../src/dock/reach.js';

interface FakeGrab extends Grab {
    dismissed: number;
    readonly id: string;
}

function makeGrab(id: string): FakeGrab {
    const g: FakeGrab = {
        id,
        dismissed: 0,
        dismiss() {
            g.dismissed++;
        },
    };
    return g;
}

/** Simulates GNOME Shell's overview + sharedGrab(global) with both efny-dock and efny-menubar attached. */
function makeShellOverview() {
    const fakeGlobal: Record<string, unknown> = {};
    const own = makeGrab('overview');
    const standIns: FakeGrab[] = [];
    let modalCount = 1;
    let hasOverviewGrab = true;

    const ports = () => ({
        shared: sharedGrab(fakeGlobal),
        overviewGrab: () => overviewGrab(hasOverviewGrab ? {_grab: own} : {}),
        grab: () => {
            const g = makeGrab(`stand-in-${standIns.length + 1}`);
            standIns.push(g);
            return g;
        },
        modals: () => modalCount,
    });

    const dock = new OverviewPointer(ports());
    const menubar = new OverviewPointer(ports());

    return {
        fakeGlobal,
        own,
        standIns,
        dock,
        menubar,
        shared: () => sharedGrab(fakeGlobal),
        setModals: (n: number) => {
            modalCount = n;
        },
        setHasOverviewGrab: (v: boolean) => {
            hasOverviewGrab = v;
        },
    };
}

describe('dock & menubar overview: sharedGrab coordination', () => {
    test('dock and menubar resolve to the exact same SharedGrab instance on global', () => {
        const s = makeShellOverview();
        assert.equal(s.dock.ports.shared, s.menubar.ports.shared);
        assert.equal(s.dock.ports.shared, sharedGrab(s.fakeGlobal));
    });

    test('pointer moves from overview -> dock -> overview -> menubar -> overview without leaking stand-in grabs', () => {
        const s = makeShellOverview();
        // Enter dock
        assert.equal(s.dock.follow(0, true), true);
        assert.equal(s.dock.out, true);
        assert.equal(s.dock.touched, true);
        assert.equal(s.own.dismissed, 1);
        assert.equal(s.shared().holder, s.dock);
        assert.equal(s.shared().standIn, null);

        // Leave dock back into overview: dock takes stand-in grab
        assert.equal(s.dock.follow(0, false), true);
        assert.equal(s.dock.out, false);
        assert.equal(s.standIns.length, 1);
        assert.equal(s.shared().standIn, s.standIns[0]);
        assert.equal(s.standIns[0].dismissed, 0);

        // Enter menubar: menubar dismisses dock's stand-in grab and becomes holder
        assert.equal(s.menubar.follow(0, true), true);
        assert.equal(s.menubar.out, true);
        assert.equal(s.standIns[0].dismissed, 1);
        assert.equal(s.shared().standIn, null);
        assert.equal(s.shared().holder, s.menubar);

        // Leave menubar back into overview: menubar takes a fresh stand-in grab
        assert.equal(s.menubar.follow(0, false), true);
        assert.equal(s.menubar.out, false);
        assert.equal(s.standIns.length, 2);
        assert.equal(s.shared().standIn, s.standIns[1]);
        assert.equal(s.standIns[1].dismissed, 0);

        // Overview closes: stand-in grab dismissed and shared state reset cleanly
        s.dock.end();
        s.menubar.end();
        assert.equal(s.standIns[1].dismissed, 1);
        assert.equal(s.shared().standIn, null);
        assert.equal(s.shared().holder, null);
    });

    test('direct handoff dock -> menubar works cleanly regardless of signal callback order', () => {
        // Order A: menubar hears position-invalidated BEFORE dock
        {
            const s = makeShellOverview();
            s.dock.follow(0, true);
            assert.equal(s.shared().holder, s.dock);

            s.menubar.follow(0, true);
            s.dock.follow(0, false);

            assert.equal(s.menubar.out, true);
            assert.equal(s.dock.out, false);
            assert.equal(s.shared().holder, s.menubar);
            assert.equal(s.shared().standIn, null, 'dock saw menubar took holder and did not steal a stand-in grab');
            assert.equal(s.standIns.length, 0);
        }

        // Order B: dock hears position-invalidated BEFORE menubar
        {
            const s = makeShellOverview();
            s.dock.follow(0, true);
            s.dock.follow(0, false);
            assert.equal(s.standIns.length, 1);
            assert.equal(s.standIns[0].dismissed, 0);

            s.menubar.follow(0, true);
            assert.equal(s.menubar.out, true);
            assert.equal(s.dock.out, false);
            assert.equal(s.standIns[0].dismissed, 1, 'menubar dismissed the stand-in dock just took');
            assert.equal(s.shared().standIn, null);
            assert.equal(s.shared().holder, s.menubar);
        }
    });

    test('direct handoff menubar -> dock works cleanly regardless of signal callback order', () => {
        // Order A: dock hears position-invalidated BEFORE menubar
        {
            const s = makeShellOverview();
            s.menubar.follow(0, true);
            s.dock.follow(0, true);
            s.menubar.follow(0, false);

            assert.equal(s.dock.out, true);
            assert.equal(s.menubar.out, false);
            assert.equal(s.shared().holder, s.dock);
            assert.equal(s.shared().standIn, null);
            assert.equal(s.standIns.length, 0);
        }

        // Order B: menubar hears position-invalidated BEFORE dock
        {
            const s = makeShellOverview();
            s.menubar.follow(0, true);
            s.menubar.follow(0, false);
            s.dock.follow(0, true);

            assert.equal(s.dock.out, true);
            assert.equal(s.menubar.out, false);
            assert.equal(s.standIns.length, 1);
            assert.equal(s.standIns[0].dismissed, 1);
            assert.equal(s.shared().standIn, null);
            assert.equal(s.shared().holder, s.dock);
        }
    });

    test('neither program steps out while a button is held, a dialog modal is open, or _grab is absent', () => {
        const s = makeShellOverview();
        for (const bit of [1 << 8, 1 << 9, 1 << 10]) {
            assert.equal(s.dock.follow(bit, true), false);
            assert.equal(s.menubar.follow(bit, true), false);
        }
        s.setModals(2);
        assert.equal(s.dock.follow(0, true), false);
        assert.equal(s.menubar.follow(0, true), false);
        s.setModals(1);
        s.setHasOverviewGrab(false);
        assert.equal(s.dock.follow(0, true), false);
        assert.equal(s.menubar.follow(0, true), false);
        assert.equal(s.own.dismissed, 0);
    });

    test('dock reach check combined with popupOpen feeds OverviewPointer', () => {
        const s = makeShellOverview();
        const reach = {x: 400, y: 1000, width: 500, height: 80};
        const pointerIsDocks = (popupOpen: boolean, x: number, y: number) => popupOpen || inside(reach, x, y);

        assert.equal(s.dock.follow(0, pointerIsDocks(false, 100, 100)), false);
        assert.equal(s.dock.follow(0, pointerIsDocks(false, 500, 1020)), true);
        assert.equal(s.dock.out, true);
        // While a dock popup is open, moving off the dock reach keeps grab out
        assert.equal(s.dock.follow(0, pointerIsDocks(true, 100, 100)), false);
        assert.equal(s.dock.out, true);
        // Once popup closes, moving off the reach returns stand-in grab
        assert.equal(s.dock.follow(0, pointerIsDocks(false, 100, 100)), true);
        assert.equal(s.dock.out, false);
        assert.equal(s.standIns.length, 1);
    });

    test('an untouched dock detaching while overview is open preserves menubar\'s stand-in grab and holder', () => {
        // Case 1: menubar touched overview and took a stand-in grab; untouched dock tears down.
        {
            const s = makeShellOverview();
            s.menubar.follow(0, true);
            s.menubar.follow(0, false);
            assert.equal(s.standIns.length, 1);
            assert.equal(s.standIns[0].dismissed, 0);
            assert.equal(s.shared().holder, s.menubar);

            assert.equal(s.dock.detach(), false);
            assert.equal(s.standIns[0].dismissed, 0, 'untouched dock must not dismiss menubar\'s stand-in');
            assert.equal(s.shared().standIn, s.standIns[0]);
            assert.equal(s.shared().holder, s.menubar);
        }

        // Case 2: menubar currently holds the pointer (out === true); untouched dock tears down.
        {
            const s = makeShellOverview();
            s.menubar.follow(0, true);
            assert.equal(s.menubar.out, true);

            assert.equal(s.dock.detach(), false);
            assert.equal(s.shared().holder, s.menubar);

            // When menubar later leaves, it still takes a stand-in grab because holder was preserved.
            s.menubar.follow(0, false);
            assert.equal(s.standIns.length, 1);
            assert.equal(s.shared().standIn, s.standIns[0]);
        }

        // Case 3: untouched menubar tears down while dock holds stand-in or has out === true.
        {
            const s = makeShellOverview();
            s.dock.follow(0, true);
            assert.equal(s.menubar.detach(), false);
            assert.equal(s.shared().holder, s.dock);
            s.dock.follow(0, false);
            assert.equal(s.standIns.length, 1);
            assert.equal(s.menubar.detach(), false);
            assert.equal(s.standIns[0].dismissed, 0);
        }

        // Case 4: touched dock detaching returns true and cleans up shared grab so caller closes overview.
        {
            const s = makeShellOverview();
            s.dock.follow(0, true);
            s.dock.follow(0, false);
            assert.equal(s.standIns.length, 1);

            assert.equal(s.dock.detach(), true);
            assert.equal(s.standIns[0].dismissed, 1);
            assert.equal(s.shared().standIn, null);
            assert.equal(s.shared().holder, null);
            assert.equal(s.dock.touched, false);
            assert.equal(s.dock.out, false);
        }
    });
});

describe('dock host: the private shell members, guarded', () => {
    test('the overview\'s grab when it has one', () => {
        const grab = {dismiss: () => {}};
        assert.equal(overviewGrab({_grab: grab}), grab);
    });

    test('a shell without `_grab` (or with something else there) has none', () => {
        for (const overview of [{}, {_grab: null}, {_grab: undefined}, {_grab: 3}, {_grab: {}}, {_grab: {dismiss: true}},
            null, undefined, 7]) {
            assert.equal(overviewGrab(overview), null, JSON.stringify(overview));
        }
    });

    test('a `_grab` getter that throws is no grab, not an error', () => {
        const overview = {get _grab() {
            throw new Error('gone');
        }};
        assert.equal(overviewGrab(overview), null);
    });

    test('the drop target is set and removed on our actor', () => {
        const actor: {_delegate?: unknown} = {};
        const target = {handleDragOver: () => 0, acceptDrop: () => true};
        assert.equal(setDropTarget(actor, target), true);
        assert.equal(actor._delegate, target);
        assert.equal(setDropTarget(actor, null), true);
        assert.equal('_delegate' in actor, false);
    });

    test('an actor that will not take one (a sealed object): false, never a throw', () => {
        const sealed = Object.freeze({});
        assert.equal(setDropTarget(sealed, {handleDragOver: () => 0, acceptDrop: () => true}), false);
        const locked = Object.defineProperty({}, '_delegate', {value: 1, configurable: false});
        assert.equal(setDropTarget(locked, null), false);
    });
});
