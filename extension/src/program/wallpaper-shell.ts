/**
 * A blurred piece of the wallpaper, over the real one and under every
 * window, for a program whose window is see-through: that cannot blur what
 * is behind it itself.
 *
 * It is drawn by the shell's own code for backgrounds, so it is right for
 * whatever picture, slideshow, zoom and monitor there is. It is blurred once
 * and kept, until the wallpaper or the piece changes.
 */

import type Clutter from 'gi://Clutter';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as Background from 'resource:///org/gnome/shell/ui/background.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const RADIUS = 40;

interface Manager {
    backgroundActor: {content: {background: {_animation?: unknown}}} | null;
    connect(signal: string, callback: () => void): number;
    destroy(): void;
}

/** A piece of a monitor, from its top left corner. */
export interface Piece {
    readonly y: number;
    readonly height: number;
}

export class BlurredWallpaper {
    /** What to show, and to put effects on that come after the blur. */
    readonly actor: St.Widget;
    /** The piece before it is blurred. */
    readonly plain = new St.Widget({reactive: false, clip_to_allocation: true});
    readonly #blurred = new St.Widget({reactive: false, clip_to_allocation: true});
    readonly #whole = new St.Widget({reactive: false});
    readonly #changed: () => void;
    #manager: Manager | null = null;

    /** `changed` is called whenever there is another picture. */
    constructor(name: string, changed: () => void) {
        this.#changed = changed;
        this.actor = new St.Widget({name, reactive: false, visible: false});
        this.#blurred.add_effect(new Shell.BlurEffect({mode: Shell.BlurMode.ACTOR, radius: RADIUS, brightness: 1}));
        this.plain.add_child(this.#whole);
        this.#blurred.add_child(this.plain);
        this.actor.add_child(this.#blurred);
        (Main.layoutManager as unknown as {_backgroundGroup: Clutter.Actor})._backgroundGroup.add_child(this.actor);
    }

    /** The picture changes by itself, which it does not say. */
    get slideshow(): boolean {
        return Boolean(this.#manager?.backgroundActor?.content.background._animation);
    }

    /** Shows `piece` of the primary monitor, all across it. */
    lay(piece: Piece): void {
        this.#manager?.destroy();
        this.#manager = null;
        const m = Main.layoutManager.primaryMonitor;
        if (!m) return;
        this.actor.set_position(m.x, m.y + piece.y);
        for (const a of [this.actor, this.#blurred, this.plain]) a.set_size(m.width, piece.height);
        this.#whole.set_position(0, -piece.y);
        this.#whole.set_size(m.width, m.height);
        const manager = new (Background as unknown as {BackgroundManager: new (params: object) => Manager}).BackgroundManager({
            container: this.#whole, monitorIndex: m.index, controlPosition: false,
        });
        this.#manager = manager;
        for (const signal of ['loaded', 'changed']) manager.connect(signal, this.#changed);
    }

    destroy(): void {
        this.#manager?.destroy();
        this.#manager = null;
        this.actor.destroy();
    }
}
