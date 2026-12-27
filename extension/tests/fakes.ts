// Test doubles: for the cabbie controller a manual clock and a recording
// bus; for the snake bridge / menubar a recording window and its shell.

import type {Timer} from '../src/cabbie/debounce.js';
import type {CabbieBus} from '../src/cabbie/controller.js';
import type {FocusTuple} from '../src/cabbie/focus.js';
import type {SettingVariant} from '../src/cabbie/status.js';
import type {App, Win, WinEnv} from '../src/snake-bridge/window-acts.js';

/** A clock that only moves when the test says so. */
export class FakeTimer implements Timer {
    now = 0;
    #next = 1;
    #due = new Map<number, {at: number; callback: () => void}>();

    schedule(ms: number, callback: () => void): number {
        const handle = this.#next++;
        this.#due.set(handle, {at: this.now + ms, callback});
        return handle;
    }

    cancel(handle: number): void {
        if (!this.#due.delete(handle)) throw new Error(`cancel of unknown handle ${handle}`);
    }

    get pendingCount(): number {
        return this.#due.size;
    }

    advance(ms: number): void {
        const until = this.now + ms;
        for (;;) {
            let first: [number, {at: number; callback: () => void}] | null = null;
            for (const entry of this.#due) {
                if (entry[1].at <= until && (first === null || entry[1].at < first[1].at)) {
                    first = entry;
                }
            }
            if (first === null) break;
            this.#due.delete(first[0]);
            this.now = first[1].at;
            first[1].callback();
        }
        this.now = until;
    }
}

export interface Deferred<T> {
    promise: Promise<T>;
    resolve(value: T): void;
    reject(error: unknown): void;
}

function deferred<T>(): Deferred<T> {
    let resolve!: (value: T) => void;
    let reject!: (error: unknown) => void;
    const promise = new Promise<T>((res, rej) => {
        resolve = res;
        reject = rej;
    });
    return {promise, resolve, reject};
}

export type Call =
    | ['SetEnabled', boolean]
    | ['SetFocus', FocusTuple]
    | ['SetFeature', string, boolean]
    | ['SetSetting', string, SettingVariant]
    | ['Status'];

/** Records calls in order; each `Status()` waits until the test settles it. */
export class FakeBus implements CabbieBus {
    calls: Call[] = [];
    statusReplies: Deferred<unknown>[] = [];

    setEnabled(enabled: boolean): void {
        this.calls.push(['SetEnabled', enabled]);
    }

    setFocus(focus: FocusTuple): void {
        this.calls.push(['SetFocus', focus]);
    }

    setFeature(name: string, on: boolean): void {
        this.calls.push(['SetFeature', name, on]);
    }

    setSetting(name: string, value: SettingVariant): void {
        this.calls.push(['SetSetting', name, value]);
    }

    status(): Promise<unknown> {
        this.calls.push(['Status']);
        const reply = deferred<unknown>();
        this.statusReplies.push(reply);
        return reply.promise;
    }

    /** Calls since the last take, then forget them. */
    take(): Call[] {
        const calls = this.calls;
        this.calls = [];
        return calls;
    }
}

/** Let settled promise callbacks run. */
export function flush(): Promise<void> {
    return new Promise(resolve => setTimeout(resolve, 0));
}

// -- Global menu ------------------------------------------------------------

/** A window that records what is done to it and holds its own state. */
/** Meta.WindowType values the fakes use (NORMAL is 0). */
export const WINDOW_TYPE = {NORMAL: 0, DIALOG: 3, MODAL_DIALOG: 4, UTILITY: 6, SPLASHSCREEN: 7} as const;

/** Shell.AppState values (RUNNING is 2). */
export const APP_STATE = {STOPPED: 0, STARTING: 1, RUNNING: 2} as const;

let nextWinId = 1;

export class FakeWin implements Win {
    calls: string[] = [];
    readonly id = nextWinId++;
    type: number = WINDOW_TYPE.NORMAL;
    skipTaskbar = false;
    attachedDialog = false;
    overrideRedirect = false;
    canMinimize = true;
    maximized = false;
    above = false;
    sticky = false;
    fullscreen = false;
    workspace: number | null = 0;
    monitor = 0;

    constructor(readonly name = 'w') {}

    #record(call: string): void {
        this.calls.push(call);
    }

    minimize(): void { this.#record('minimize'); }
    unminimize(): void { this.#record('unminimize'); }
    maximize(): void { this.#record('maximize'); this.maximized = true; }
    unmaximize(): void { this.#record('unmaximize'); this.maximized = false; }
    is_maximized(): boolean { return this.maximized; }
    is_above(): boolean { return this.above; }
    make_above(): void { this.#record('make_above'); this.above = true; }
    unmake_above(): void { this.#record('unmake_above'); this.above = false; }
    is_on_all_workspaces(): boolean { return this.sticky; }
    stick(): void { this.#record('stick'); this.sticky = true; }
    unstick(): void { this.#record('unstick'); this.sticky = false; }
    is_fullscreen(): boolean { return this.fullscreen; }
    make_fullscreen(): void { this.#record('make_fullscreen'); this.fullscreen = true; }
    unmake_fullscreen(): void { this.#record('unmake_fullscreen'); this.fullscreen = false; }
    change_workspace(ws: unknown): void { this.#record(`change_workspace ${(ws as {n: number}).n}`); }
    move_to_monitor(m: number): void { this.#record(`move_to_monitor ${m}`); }
    activate(t: number): void { this.#record(`activate ${t}`); }
    delete(t: number): void { this.#record(`delete ${t}`); }
    get_workspace(): {index(): number} | null {
        const n = this.workspace;
        return n === null ? null : {index: () => n};
    }
    get_monitor(): number { return this.monitor; }
    get_id(): number { return this.id; }
    get_window_type(): number { return this.type; }
    is_skip_taskbar(): boolean { return this.skipTaskbar; }
    is_attached_dialog(): boolean { return this.attachedDialog; }
    is_override_redirect(): boolean { return this.overrideRedirect; }
    can_minimize(): boolean { return this.canMinimize; }
}

/**
 * A Shell.App's quit slice. Any accessor beyond it throws, standing for
 * the C assertion a window-backed app hits (get_name and the like).
 */
export class FakeApp implements App {
    calls: string[] = [];
    constructor(public windowBacked = false, public state: number = APP_STATE.RUNNING, public quitSupported = true) {}
    is_window_backed(): boolean { return this.windowBacked; }
    get_state(): number { return this.state; }
    request_quit(): boolean {
        if (this.windowBacked) throw new Error('request_quit on a window-backed app');
        this.calls.push('request_quit');
        return this.quitSupported;
    }
    get_name(): string { throw new Error('get_name asserts on a window-backed app'); }
    get_id(): string { throw new Error('get_id read'); }
}

/** The app's windows and its workspaces, recording workspace activation. */
export class FakeWinEnv implements WinEnv {
    activated: string[] = [];
    /** Every window, the app's and others' (defaults to the app's). */
    all: FakeWin[];
    /** The tracker's app per window; windows not in it have none. */
    apps = new Map<Win, App>();
    readonly normalWindowType = WINDOW_TYPE.NORMAL;
    readonly runningAppState = APP_STATE.RUNNING;
    constructor(public windows: FakeWin[], public workspaces = 2, public time = 1234) {
        this.all = windows;
    }

    appWindows(): Win[] { return this.windows; }
    allWindows(): Win[] { return this.all; }
    appOf(win: Win): App | null { return this.apps.get(win) ?? null; }
    workspace(index: number): {n: number; activate(time: number): void} | null {
        if (index < 0 || index >= this.workspaces) return null;
        return {n: index, activate: (t: number) => { this.activated.push(`ws ${index} at ${t}`); }};
    }
    now(): number { return this.time; }
}
