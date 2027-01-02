// Test doubles for the headless dock controller: settings with typed values,
// an environment whose apps the test changes, and a recording sink.

import type {DockEnv, DockView} from '../src/dock/controller.js';
import type {AppFacts, DockItem} from '../src/dock/model.js';
import type {DockConfig} from '../src/dock/settings.js';

type Value = boolean | number | string | readonly string[];

export class FakeDockSettings {
    values = new Map<string, Value>([
        ['dock-enabled', false],
        ['dock-icon-size', 48],
        ['dock-show-indicators', true],
        ['dock-magnification', 88],
        ['dock-animate-opening', true],
        ['dock-opacity', 55],
        ['dock-grid-opacity', 82],
        ['dock-show-apps-button', true],
    ]);
    handlers = new Map<number, {signal: string; callback: () => void}>();
    #next = 1;
    failConnect = false;
    failGet = false;

    get_boolean(key: string): boolean {
        if (this.failGet) throw new Error('get_boolean failed');
        return this.values.get(key) as boolean;
    }

    get_int(key: string): number {
        return this.values.get(key) as number;
    }

    set(key: string, value: Value): void {
        this.values.set(key, value);
        for (const h of [...this.handlers.values()]) if (h.signal === `changed::${key}`) h.callback();
    }

    connect(signal: string, callback: () => void): number {
        if (this.failConnect) throw new Error('connect failed');
        const id = this.#next++;
        this.handlers.set(id, {signal, callback});
        return id;
    }

    disconnect(id: number): void {
        if (!this.handlers.delete(id)) throw new Error(`no handler ${id}`);
    }
}

export class FakeEnv implements DockEnv {
    settings = new FakeDockSettings();
    facts: AppFacts = {favorites: [], running: []};
    appWatchers = new Set<() => void>();
    failFacts = false;
    timer?: DockEnv['timer'];

    appFacts(): AppFacts {
        if (this.failFacts) throw new Error('facts failed');
        return this.facts;
    }

    watchApps(callback: () => void): () => void {
        this.appWatchers.add(callback);
        return () => {
            if (!this.appWatchers.delete(callback)) throw new Error('app watcher removed twice');
        };
    }

    appsChanged(facts: AppFacts): void {
        this.facts = facts;
        for (const w of [...this.appWatchers]) w();
    }

    /** Signal connections still held. */
    get connections(): number {
        return this.settings.handlers.size + this.appWatchers.size;
    }
}

export class RecordingView implements DockView {
    shown: {items: readonly DockItem[]; config: DockConfig}[] = [];
    destroys = 0;

    show(items: readonly DockItem[], config: DockConfig): void {
        this.shown.push({items, config});
    }

    destroy(): void {
        this.destroys++;
    }

    get last() {
        return this.shown[this.shown.length - 1];
    }
}
