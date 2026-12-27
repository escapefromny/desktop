/**
 * A program's windows in the overview: moved into a layer of their own
 * above it, where they can be seen, and given the pointer while it is on
 * them (`overview-rules.ts`). The layer is needed because Mutter restacks
 * windows among all children of their parent, so that straight in
 * `uiGroup` they would sink under the overview as soon as one opened.
 *
 * The keys stay with the shell, so that typing searches, except while a
 * menu of ours is open.
 *
 * It comes from the dock's host. `destroy()` puts everything back in any
 * state; if the overview's own grab is gone by then the overview is
 * closed, as it would be left without one.
 */

import Clutter from 'gi://Clutter';
import type Meta from 'gi://Meta';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import type {LogOnce} from './log-once.js';
import {OverviewPointer, sharedGrab, type Grab} from './overview-rules.js';

type Source = {connect(signal: string, callback: (...args: never[]) => unknown): number; disconnect(id: number): void};

export interface Lifted {
    /** The program's main window. */
    readonly window: Meta.Window | null;
    /** Whether the point is on it. */
    reaches(x: number, y: number): boolean;
}

/** `Main.overview._grab`, private to the shell: without it windows are seen in the overview, and get no input. */
function overviewGrab(): Grab | null {
    const grab = (Main.overview as unknown as {_grab?: Partial<Grab> | null})._grab;
    return typeof grab?.dismiss === 'function' ? grab as Grab : null;
}

export class ProgramInOverview {
    readonly #program: Lifted;
    readonly #log: LogOnce;
    readonly #signals: [Source, number][] = [];
    readonly #layer: Clutter.Actor;
    readonly #lifted = new Map<Clutter.Actor, {home: Clutter.Actor | null; gone: number}>();
    readonly #keys: St.Widget;
    readonly #tracker = global.backend.get_cursor_tracker();
    readonly #pointer = new OverviewPointer({
        shared: sharedGrab(global),
        overviewGrab,
        grab: () => global.stage.grab(global.stage) as unknown as Grab,
        modals: () => Main.modalCount,
    });
    #moves = 0;

    /** `name` tells its actors from other programs'. */
    constructor(name: string, program: Lifted, log: LogOnce) {
        this.#program = program;
        this.#log = log;
        this.#layer = new Clutter.Actor({name: `${name}-overview`, width: 0, height: 0});
        this.#keys = new St.Widget({name: `${name}-keys`, can_focus: true, reactive: false});
        Main.layoutManager.uiGroup.add_child(this.#keys);
        Main.layoutManager.uiGroup.insert_child_above(this.#layer, Main.layoutManager.overviewGroup);
        this.#on('showing', () => this.#enter());
        this.#on('shown', () => this.#follow());
        this.#on('hiding', () => this.#stay());
        this.#on('hidden', () => this.#leave());
        if (Main.overview.visible) this.#enter();
    }

    /** One of the program's windows appeared. */
    window(win: Meta.Window): void {
        if (this.#moves) this.#lift(win);
    }

    destroy(): void {
        for (const [source, id] of this.#signals) source.disconnect(id);
        this.#signals.length = 0;
        const close = this.#leave(false) && Main.overview.visible;
        this.#keys.destroy();
        this.#layer.destroy();
        if (close) Main.overview.hide();
    }

    #on(signal: string, run: () => void): void {
        const overview = Main.overview as unknown as Source;
        this.#signals.push([overview, overview.connect(signal, this.#log.guard(`overview:${signal}`, `following the overview's ${signal}`, run))]);
    }

    #enter(): void {
        const win = this.#program.window;
        if (win) this.#lift(win);
        this.#moves ||= this.#tracker.connect('position-invalidated',
            this.#log.guard('overview:pointer', 'following the pointer', () => this.#follow()));
    }

    #lift(win: Meta.Window): void {
        const actor = win.get_compositor_private() as Clutter.Actor | null;
        if (!actor || this.#lifted.has(actor)) return;
        const gone = actor.connect('destroy', this.#log.guard('overview:destroy', 'letting a window go', () => {
            this.#lifted.delete(actor);
            this.#follow();
            this.#giveKeys();
        }));
        const home = actor.get_parent();
        this.#lifted.set(actor, {home, gone});
        home?.remove_child(actor);
        this.#layer.add_child(actor);
        this.#giveKeys();
    }

    /** A menu is open. */
    get #open(): boolean {
        const main = this.#program.window?.get_compositor_private();
        return [...this.#lifted.keys()].some(actor => actor !== main);
    }

    #follow(): void {
        if (!this.#moves) return;
        const [x, y, mods] = global.get_pointer();
        if (this.#pointer.follow(mods, this.#open || this.#program.reaches(x, y))) this.#giveKeys();
    }

    #stay(): void {
        this.#pointer.leave();
        this.#giveKeys();
    }

    /** With no grab, keys go to the focused window unless an actor has them: ours does, but not from our menus. */
    #giveKeys(): void {
        const {stage} = global;
        const hold = this.#pointer.out && !this.#open;
        if (hold && !stage.get_key_focus()) stage.set_key_focus(this.#keys);
        else if (!hold && stage.get_key_focus() === this.#keys) stage.set_key_focus(null as never);
    }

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
