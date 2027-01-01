/**
 * The wallpaper behind the dock, blurred, as it is behind the menu bar. The
 * dock says what shape it has, which changes as its icons grow, and only
 * that much of a blurred strip along the monitor is shown: the strip itself
 * stays as it is, so that it need not be blurred again each time.
 */

import Cogl from 'gi://Cogl';
import GObject from 'gi://GObject';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import type {LogOnce} from '../program/log-once.js';
import {BlurredWallpaper} from '../program/wallpaper-shell.js';
import type {Rect} from './geometry.js';

/** The dock's corners (`paint::CORNER` in crates/dock). */
const CORNER = 16;
/** Clutter draws an effect's actor into a texture that starts this much before it, and is so much larger. */
const BEFORE = 2;
const LARGER = 3;

/** Shows only a rounded rectangle of its actor. */
const Rounded = GObject.registerClass({GTypeName: 'EfnyDockRounded'}, class extends Shell.GLSLEffect {
    override vfunc_build_pipeline(): void {
        this.add_glsl_snippet(Cogl.SnippetHook.FRAGMENT as never,
            'uniform vec2 size; uniform vec4 shape; uniform float corner;',
            `vec2 out_by = abs(cogl_tex_coord_in[0].xy * size - shape.xy - shape.zw / 2.0) - shape.zw / 2.0 + corner;
            cogl_color_out *= clamp(0.5 + corner - length(max(out_by, 0.0)), 0.0, 1.0);`, false);
    }

    /** `shape` in an actor of `width` by `height`. */
    show(width: number, height: number, shape: Rect): void {
        const set = (name: string, values: number[]) =>
            this.set_uniform_float(this.get_uniform_location(name), values.length, values);
        set('size', [width + LARGER, height + LARGER]);
        set('shape', [shape.x + BEFORE, shape.y + BEFORE, shape.width, shape.height]);
        set('corner', [CORNER]);
        this.queue_repaint();
    }
});

export class DockBackdrop {
    readonly #wallpaper = new BlurredWallpaper('efny-dock-backdrop', () => {});
    readonly #rounded = new Rounded();
    readonly #frame: () => Rect | null;
    readonly #monitors: number;
    /** In the dock's window. */
    #shape: Rect | null = null;
    /** What of the monitor the strip is, and of which monitor. */
    #laid = '';

    /** `frame`: where the dock's window is, if it is there. */
    constructor(frame: () => Rect | null, log: LogOnce) {
        this.#frame = frame;
        this.#wallpaper.actor.add_effect(this.#rounded);
        this.#monitors = Main.layoutManager.connect('monitors-changed', log.guard('failed:backdrop', 'laying out the backdrop', () => {
            this.#laid = '';
            this.update();
        }));
    }

    /** What the dock says it looks like, or null when it is gone. */
    shape(shape: Rect | null): void {
        this.#shape = shape;
        this.update();
    }

    /** The dock's window may be somewhere else. */
    update(): void {
        const [frame, shape, m] = [this.#frame(), this.#shape, Main.layoutManager.primaryMonitor];
        this.#wallpaper.actor.visible = Boolean(frame && shape && m);
        if (!frame || !shape || !m) return;
        // Whole pixels for the strip, and the rest for where the shape is in it.
        const top = frame.y + shape.y - m.y;
        const y = Math.floor(top);
        const height = Math.ceil(top + shape.height) - y;
        const laid = [m.index, m.width, m.height, y, height].join();
        if (laid !== this.#laid) {
            this.#laid = laid;
            this.#wallpaper.lay({y, height});
        }
        this.#rounded.show(m.width, height, {x: frame.x + shape.x - m.x, y: top - y, width: shape.width, height: shape.height});
    }

    destroy(): void {
        Main.layoutManager.disconnect(this.#monitors);
        this.#wallpaper.destroy();
    }
}
