/**
 * The program's dock in the overview. While the overview is shown its
 * windows (the dock, its menus and stack views) are moved into a layer of
 * the host's own above the overview, and the overview's grab is shared
 * with `efny-menubar` via `OverviewPointer` + `sharedGrab(global)` from
 * `../program/overview-rules.js` so both programs cleanly hand off pointer
 * input without fighting over GNOME Shell's stand-in grab.
 *
 * Also holds the overview dash's space for the dock's band
 * (`OverviewDashSpace`, other docks respected).
 *
 * `destroy()` in any state: the stand-in grab dismissed, the windows put
 * back, the pointer watch and signals dropped, the dash given back. If the
 * overview's own grab was let go while it is still shown, the overview is
 * closed so it is never left without a grab.
 */

import Clutter from 'gi://Clutter';
import type Meta from 'gi://Meta';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import type {LogOnce} from '../program/log-once.js';
import {type Grab, OverviewPointer, sharedGrab} from '../program/overview-rules.js';
import type {Rect} from './geometry.js';
import {OverviewDashSpace} from './overview-shell.js';
import {overviewGrab} from './private-api.js';
import {inside, RESERVED} from './reach.js';

type Source = {connect(signal: string, callback: (...args: never[]) => unknown): number; disconnect(id: number): void};

export interface OverviewDock {
    readonly window: Meta.Window | null;
    readonly popupOpen: boolean;
    owns(win: Meta.Window): boolean;
    /** The dock's part of the screen; `magnified`: as tall as its icons grow. */
    reach(magnified: boolean): Rect | null;
}

interface Lifted {
    home: Clutter.Actor | null;
    gone: number;
}

export class DockInOverview {
    /** Above the overview, ours alone (also hidden from DND pick by `DockDrag`). */
    readonly layer = new Clutter.Actor({name: 'efny-dock-process-layer', width: 0, height: 0});
    readonly #dock: OverviewDock;
    readonly #log: LogOnce;
    readonly #signals: [Source, number][] = [];
    readonly #lifted = new Map<Clutter.Actor, Lifted>();
    readonly #dash: OverviewDashSpace;
    readonly #keys = new St.Widget({name: 'efny-dock-process-keys', can_focus: true, reactive: false});
    readonly #tracker = global.backend.get_cursor_tracker();
    readonly #pointer = new OverviewPointer({
        shared: sharedGrab(global),
        overviewGrab: () => overviewGrab(Main.overview),
        grab: () => global.stage.grab(global.stage) as unknown as Grab,
        modals: () => Main.modalCount,
    });
    #moves = 0;

    constructor(dock: OverviewDock, log: LogOnce) {
        this.#dock = dock;
        this.#log = log;
        this.#dash = new OverviewDashSpace(text => log.line(text));
        this.#dash.set(RESERVED);
        Main.layoutManager.uiGroup.add_child(this.#keys);
        Main.layoutManager.uiGroup.insert_child_above(this.layer, Main.layoutManager.overviewGroup);
        this.#on(Main.overview, 'showing', () => this.#enter());
        this.#on(Main.overview, 'shown', () => this.#follow());
        this.#on(Main.overview, 'hiding', () => this.#stay());
        this.#on(Main.overview, 'hidden', () => this.#leave());
        if (Main.overview.visible) this.#enter();
    }

    /** The grab is out: the dock's reach is as tall as its magnified icons. */
    get out(): boolean {
        return this.#pointer.out;
    }

    /** One of the program's windows appeared: lifted at once while the overview is shown. */
    window(win: Meta.Window): void {
        if (this.#moves) this.#lift(win);
    }

    destroy(): void {
        for (const [source, id] of this.#signals) source.disconnect(id);
        this.#signals.length = 0;
        const close = this.#leave(false) && Main.overview.visible;
        this.#dash.destroy();
        this.#keys.destroy();
        this.layer.destroy();
        if (close) Main.overview.hide();
    }

    #on(source: unknown, signal: string, run: () => void): void {
        const s = source as Source;
        this.#signals.push([s, s.connect(signal, this.#log.guard(`overview:${signal}`, `following the overview's ${signal}`, run))]);
    }

    #enter(): void {
        const win = this.#dock.window;
        if (win) this.#lift(win);
        this.#moves ||= this.#tracker.connect('position-invalidated',
            this.#log.guard('overview:pointer', 'following the pointer', () => this.#follow()));
    }

    #lift(win: Meta.Window): void {
        const actor = win.get_compositor_private() as Clutter.Actor | null;
        if (!actor || this.#lifted.has(actor)) return;
        const gone = actor.connect('destroy', this.#log.guard('overview:destroy', 'letting a lifted window go', () => {
            this.#lifted.delete(actor);
            this.#follow();
            this.#giveKeys();
        }));
        const home = actor.get_parent();
        this.#lifted.set(actor, {home, gone});
        home?.remove_child(actor);
        this.layer.add_child(actor);
        this.#giveKeys();
    }

    /** A menu or stack popup is open. */
    get #open(): boolean {
        const main = this.#dock.window?.get_compositor_private();
        return this.#dock.popupOpen || [...this.#lifted.keys()].some(actor => actor !== main);
    }

    #follow(): void {
        if (!this.#moves) return;
        const [x, y, mods] = global.get_pointer();
        const mine = this.#open || inside(this.#dock.reach(this.#pointer.out), x, y);
        if (this.#pointer.follow(mods, mine)) this.#giveKeys();
    }

    #stay(): void {
        this.#pointer.leave();
        this.#giveKeys();
    }

    /** With no grab, keys stay on the shell for overview search, except while a dock popup is open. */
    #giveKeys(): void {
        const {stage} = global;
        const hold = this.#pointer.out && !this.#open;
        if (hold && !stage.get_key_focus()) stage.set_key_focus(this.#keys);
        else if (!hold && stage.get_key_focus() === this.#keys) stage.set_key_focus(null as never);
    }

    /** The overview has closed (`overviewHidden = true`), or the host is tearing down (`false`). */
    #leave(overviewHidden = true): boolean {
        if (this.#moves) this.#tracker.disconnect(this.#moves);
        this.#moves = 0;
        const touched = overviewHidden ? (this.#pointer.end(), false) : this.#pointer.detach();
        this.#giveKeys();
        for (const [actor, {home, gone}] of this.#lifted) {
            actor.disconnect(gone);
            actor.get_parent()?.remove_child(actor);
            home?.add_child(actor);
        }
        this.#lifted.clear();
        return touched;
    }
}
