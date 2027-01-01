/**
 * What the shell and `efny-menubar` say to each other, over the program's
 * stdin and stdout (`program/session.ts` has the hello and the pings).
 * `crates/menubar/src/host/wire.rs` is the other end. A change to a
 * message bumps the version; a new one need not, as either end passes over
 * what it does not know. Pure.
 */

import type {Protocol} from '../program/types.js';
import type {WindowAct, WindowFacts} from '../snake-bridge/window-acts.js';

/** To the program. */
export type ToBar =
    /** The size of the monitor it is on: it is as wide, and its menus as tall at most. */
    | {type: 'screen'; width: number; height: number}
    /** The window that has the focus, or had it before the bar's own menu. */
    | {type: 'window'; id: number; facts: WindowFacts | null}
    /** Whether the overview is up: the windows the menus are for are out of sight then. */
    | {type: 'overview'; shown: boolean}
    /** What the wallpaper behind it is on the whole, each part from 0 to 255. */
    | {type: 'backdrop'; red: number; green: number; blue: number};

/** From the program. `window` is the one whose menus the bar showed. */
export type FromBar =
    | {type: 'act'; window: number; act: WindowAct}
    /** Presses `keys`, a GTK accelerator, in it. */
    | {type: 'keys'; window: number; keys: string}
    /** Something was started from the overview, which would hide it. */
    | {type: 'leave-overview'};

const PLAIN: ReadonlySet<string> = new Set([
    'minimize', 'toggle-maximize', 'toggle-above', 'toggle-sticky', 'toggle-fullscreen',
    'hide-app', 'hide-others', 'show-all', 'quit-app', 'close-window',
]);
/** The longest accelerator there is reason for. */
const MAX_KEYS = 100;

const whole = (n: unknown): n is number => Number.isInteger(n) && (n as number) >= 0;

function actOf(value: unknown): WindowAct | null {
    if (typeof value !== 'object' || value === null) return null;
    const {kind, index} = value as {kind?: unknown; index?: unknown};
    if (typeof kind !== 'string') return null;
    if (kind === 'workspace' || kind === 'monitor') return whole(index) ? {kind, index} : null;
    return PLAIN.has(kind) ? {kind} as WindowAct : null;
}

export const MENUBAR_PROTOCOL: Protocol<FromBar> = {
    version: 1,
    decode: m => {
        if (m.type === 'leave-overview') return {type: 'leave-overview'};
        // 0 is no window.
        if (!whole(m.window) || m.window === 0) return null;
        if (m.type === 'act') {
            const act = actOf(m.act);
            return act && {type: 'act', window: m.window, act};
        }
        if (m.type === 'keys' && typeof m.keys === 'string' && m.keys !== '' && m.keys.length <= MAX_KEYS) {
            return {type: 'keys', window: m.window, keys: m.keys};
        }
        return null;
    },
};
