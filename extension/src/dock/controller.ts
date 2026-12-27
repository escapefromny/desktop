/**
 * The headless dock items controller: reads settings, apps and stacks,
 * works out items in order, and hands them to a sink. Owns every signal
 * connection it makes and drops them all in `stop()`.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests
 * with fake sources and a recording sink.
 */

import type {AppFacts, DockItem} from './model.js';
import {buildItems, orderRunning} from './model.js';
import {RunningSettle} from './running-settle.js';
import {placeStacks, type StackFacts, stackItems} from './stacks/placement.js';
import type {DockConfig, SettingsReader} from './settings.js';
import {ICON_KEYS, ITEM_KEYS, readConfig} from './settings.js';
import {RUNNING_SETTLE_MS} from './tuning.js';

export interface Connectable {
    connect(signal: string, callback: (...args: never[]) => unknown): number;
    disconnect(id: number): void;
}

/** Everything the controller reads from the shell, behind an interface. */
export interface DockEnv {
    settings: SettingsReader & Connectable;
    appFacts(): AppFacts;
    /** Calls back on favorites `changed`, `app-state-changed`, `installed-changed`. Returns the unsubscribe. */
    watchApps(callback: () => void): () => void;
    /** The stacks to show, read on every refresh (their keys are `ITEM_KEYS`); none without it. */
    stacks?(): StackFacts;
    /**
     * A clock (ms) and a one-shot timer (returns its cancel). With them, an
     * app that is not pinned shows once it has run `RUNNING_SETTLE_MS`
     * (`running-settle.ts`); without them, at once.
     */
    timer?: {now(): number; later(ms: number, callback: () => void): () => void};
}

/** What the controller drives. */
export interface DockView {
    show(items: readonly DockItem[], config: DockConfig): void;
    destroy(): void;
}

export interface DockState {
    items: readonly DockItem[];
    config: DockConfig;
}

export class DockController {
    readonly #env: DockEnv;
    readonly #view: DockView;
    readonly #log: (message: string) => void;
    #settingIds: number[] = [];
    #unwatch: (() => void)[] = [];
    #runningOrder: string[] = [];
    readonly #settle = new RunningSettle(RUNNING_SETTLE_MS);
    #wake: (() => void) | null = null;
    #state: DockState | null = null;
    #stopped = false;

    constructor(env: DockEnv, view: DockView, log: (message: string) => void) {
        this.#env = env;
        this.#view = view;
        this.#log = log;
    }

    start(): void {
        const refresh = () => this.refresh();
        for (const key of [...ITEM_KEYS, ...ICON_KEYS]) {
            this.#settingIds.push(this.#env.settings.connect(`changed::${key}`, refresh));
        }
        this.#unwatch.push(this.#env.watchApps(refresh));
        this.refresh();
    }

    get state(): DockState | null {
        return this.#state;
    }

    refresh(): void {
        if (this.#stopped) return;
        try {
            const config = readConfig(this.#env.settings);
            const facts = this.#settled(this.#env.appFacts());
            this.#runningOrder = orderRunning(this.#runningOrder, facts.running, facts.favorites);
            const stacks = this.#env.stacks?.() ?? {applications: false, folders: []};
            const items = placeStacks(buildItems(facts, this.#runningOrder, config.showAppsButton),
                stackItems(stacks.applications, stacks.folders));
            this.#state = {items, config};
            this.#view.show(items, config);
        } catch (e) {
            this.#log(`[escapefromny] dock: refresh failed: ${e}`);
        }
    }

    /** `facts` with only the running apps that have settled; looks again when the next one will have. */
    #settled(facts: AppFacts): AppFacts {
        const timer = this.#env.timer;
        if (!timer) return facts;
        const {running, wait} = this.#settle.filter(facts.running, facts.favorites, timer.now());
        this.#wake?.();
        this.#wake = wait === null ? null : timer.later(wait, () => {
            this.#wake = null;
            this.refresh();
        });
        return {...facts, running};
    }

    stop(): void {
        if (this.#stopped) return;
        this.#stopped = true;
        this.#wake?.();
        this.#wake = null;
        for (const id of this.#settingIds) {
            try {
                this.#env.settings.disconnect(id);
            } catch (e) {
                this.#log(`[escapefromny] dock: disconnect failed: ${e}`);
            }
        }
        this.#settingIds = [];
        for (const unwatch of this.#unwatch) {
            try {
                unwatch();
            } catch (e) {
                this.#log(`[escapefromny] dock: unwatch failed: ${e}`);
            }
        }
        this.#unwatch = [];
        try {
            this.#view.destroy();
        } catch (e) {
            this.#log(`[escapefromny] dock: destroy failed: ${e}`);
        }
        this.#state = null;
    }
}

/** Makes and starts a controller. A start that throws is undone (view destroyed, signals dropped) before the error goes on. */
export function startController(env: DockEnv, view: DockView, log: (message: string) => void): DockController {
    const controller = new DockController(env, view, log);
    try {
        controller.start();
    } catch (e) {
        controller.stop();
        throw e;
    }
    return controller;
}
