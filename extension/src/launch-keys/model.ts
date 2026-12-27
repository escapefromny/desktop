/**
 * The Mission Control and Launchpad keys (plan "The keys", DK-65): their
 * settings, what each key does in each overview state, and adding and
 * removing their keybindings as `keys-enabled` comes and goes.
 *
 * Mission Control toggles the overview (`Main.overview.toggle()`, as
 * GNOME's own toggle-overview key does). Launchpad toggles the app grid
 * the way the dock's Show Apps tile does (`showAppsStep`): from the
 * desktop it opens the overview on the app grid; from the window picker
 * (open or opening) it switches to the app grid, because `showApps()` does
 * nothing while the overview is already shown; on the app grid (open or
 * opening) it closes the overview; and while the overview is closing it
 * opens the app grid once the close has ended, because `showApps()` during
 * the close animation only reopens the window picker.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * `index.ts` is the shell side.
 */

import {showAppsStep, type OverviewPage, type OverviewStep} from '../dock/overview-model.js';

/** Schema key (type `b`, default true): the keys are bound while it is on. */
export const KEYS_ENABLED_KEY = 'keys-enabled';
/** Schema key and keybinding name (type `as`, default `['XF86LaunchA']`). */
export const MISSION_CONTROL_KEY = 'key-mission-control';
/** Schema key and keybinding name (type `as`, default `['XF86LaunchB']`). */
export const LAUNCHPAD_KEY = 'key-launchpad';

export type LaunchKey = 'mission-control' | 'launchpad';

/** Each keybinding: its schema key, what it does, and its row's title in the preferences. */
export const LAUNCH_KEYS: readonly {key: string; action: LaunchKey; title: string}[] = [
    {key: MISSION_CONTROL_KEY, action: 'mission-control', title: 'Mission Control shortcut (blank for none)'},
    {key: LAUNCHPAD_KEY, action: 'launchpad', title: 'Launchpad shortcut (blank for none)'},
];

/** What the overview says about itself (`Main.overview` and its dash's Show Apps button). */
export interface OverviewFacts {
    /** No overview at all in this session mode (`Main.overview.isDummy`). */
    isDummy: boolean;
    /** Open or opening (`visibleTarget`). */
    visibleTarget: boolean;
    animationInProgress: boolean;
    /** `Main.overview.dash.showAppsButton.checked`: the app grid is the page shown or being opened. */
    appsChecked: boolean;
}

/**
 * Where the overview is, read as the dock reads it (`dock/overview-shell.ts`
 * `overviewPage`, DK-59): opening counts as open, on the page the Show Apps
 * button says; not open but still animating is closing.
 */
export function overviewPageOf(facts: OverviewFacts): OverviewPage {
    if (!facts.visibleTarget) return facts.animationInProgress ? 'closing' : 'closed';
    return facts.appsChecked ? 'apps' : 'windows';
}

/** One shell call for a key: an overview step, or `Main.overview.toggle()`. */
export type KeyStep = OverviewStep | {kind: 'toggle'};

/** Mission Control: the overview's own toggle, in every state (nothing without an overview). */
export function missionControlStep(facts: OverviewFacts): KeyStep {
    return facts.isDummy ? {kind: 'none'} : {kind: 'toggle'};
}

/** Launchpad: the app grid, or closing the overview when the app grid is what it shows (nothing without an overview). */
export function launchpadStep(facts: OverviewFacts): KeyStep {
    return facts.isDummy ? {kind: 'none'} : showAppsStep(overviewPageOf(facts), true);
}

/** What a key does now. */
export function keyStep(key: LaunchKey, facts: OverviewFacts): KeyStep {
    return key === 'mission-control' ? missionControlStep(facts) : launchpadStep(facts);
}

/** The shell, as `LaunchKeys` uses it. */
export interface LaunchKeysPort {
    /** The value of `keys-enabled` now. */
    enabled(): boolean;
    /** Calls `handler` on every change of `keys-enabled` until the returned function is called. */
    onEnabledChanged(handler: () => void): () => void;
    /** `Main.wm.addKeybinding` for the setting `name`; false when the shell did not add it (the name is taken). */
    addKeybinding(name: string, handler: () => void): boolean;
    removeKeybinding(name: string): void;
    /** Runs what a key does. */
    press(key: LaunchKey): void;
    /** Drops anything a key left waiting (an app grid waiting for a close to end). */
    cancelPending(): void;
    log(message: string): void;
}

/**
 * Keeps the two keybindings bound while `keys-enabled` is on: `start`
 * follows the setting, `stop` removes what was added and stops following.
 * A rebind of a bound key needs nothing here: Mutter follows a change of a
 * bound key's setting itself (an empty list binds nothing). Only names
 * this added are ever removed.
 */
export class LaunchKeys {
    readonly #port: LaunchKeysPort;
    #added: string[] = [];
    #unfollow: (() => void) | null = null;

    constructor(port: LaunchKeysPort) {
        this.#port = port;
    }

    /** The names added and not yet removed, in order. */
    get added(): readonly string[] {
        return this.#added;
    }

    get started(): boolean {
        return this.#unfollow !== null;
    }

    start(): void {
        if (this.#unfollow) return;
        this.#unfollow = this.#port.onEnabledChanged(() => this.#sync());
        this.#sync();
    }

    stop(): void {
        this.#unfollow?.();
        this.#unfollow = null;
        this.#removeAll();
        this.#port.cancelPending();
    }

    #sync(): void {
        if (this.#port.enabled()) {
            this.#addAll();
        } else if (this.#added.length) {
            this.#removeAll();
            this.#port.cancelPending();
        }
    }

    #addAll(): void {
        for (const {key, action} of LAUNCH_KEYS) {
            if (this.#added.includes(key)) continue;
            try {
                if (this.#port.addKeybinding(key, () => this.#press(action))) this.#added.push(key);
                else this.#port.log(`the ${key} keybinding was not added (the name is taken)`);
            } catch (e) {
                this.#port.log(`adding the ${key} keybinding failed: ${e}`);
            }
        }
    }

    #removeAll(): void {
        const added = this.#added;
        this.#added = [];
        for (const key of added) {
            try {
                this.#port.removeKeybinding(key);
            } catch (e) {
                this.#port.log(`removing the ${key} keybinding failed: ${e}`);
            }
        }
    }

    #press(action: LaunchKey): void {
        try {
            this.#port.press(action);
        } catch (e) {
            this.#port.log(`the ${action} key failed: ${e}`);
        }
    }
}
