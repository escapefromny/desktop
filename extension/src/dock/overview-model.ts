/**
 * The dock in the overview, the decisions: saving and putting back GNOME's
 * overview dash space (`DashSpace`), and what the Show Apps tile and Show
 * All Windows do in each overview state.
 *
 * The shell's overview layout (`ControlsManagerLayout`) reserves the
 * dash's preferred height at the bottom of the window picker and the app
 * grid whether the dash is visible or not, and ignores struts. So while
 * our dock is on, the dash is hidden and given a fixed height matching the
 * dock's resting band at the bottom. What the dash was (`visible`, and its
 * fixed natural height or none) is saved before the first write and put
 * back when the dock goes.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * `overview-shell.ts` is the shell side.
 */

/** What is saved of the dash: its visibility, and its fixed natural height (`null`: none, it sizes itself). */
export interface DashState {
    visible: boolean;
    height: number | null;
}

/** The dash, as `DashSpace` reads and writes it. `setHeight(null)` lets it size itself again. */
export interface DashPort {
    read(): DashState;
    setVisible(visible: boolean): void;
    setHeight(height: number | null): void;
}

const same = (a: DashState, b: DashState) => a.visible === b.visible && a.height === b.height;

/**
 * Takes the dash's space for the dock and gives it back exactly. Writes
 * only what differs from what the dash has now, so taking it again with the
 * same height, or giving it back twice, writes nothing.
 *
 * Ubuntu Dock and Dash to Dock hide the same dash while they are on and
 * show it again when they go, whatever ours did. So if the dash is not as
 * this left it, someone else has written it since: a later `take` saves
 * the dash as it is now (that is what to give back), and `giveBack` leaves
 * it alone (it is theirs now).
 */
export class DashSpace {
    readonly #port: DashPort;
    #saved: DashState | null = null;
    /** What `take` last left the dash as. */
    #applied: DashState | null = null;

    constructor(port: DashPort) {
        this.#port = port;
    }

    /** The dash's own state is saved (the space is taken). */
    get taken(): boolean {
        return this.#saved !== null;
    }

    /** Hides the dash with a fixed height `height`, saving what it was first. */
    take(height: number): void {
        const now = this.#port.read();
        if (!this.#saved || !this.#applied || !same(now, this.#applied)) this.#saved = {...now};
        if (now.visible) this.#port.setVisible(false);
        if (now.height !== height) this.#port.setHeight(height);
        this.#applied = {visible: false, height};
    }

    /** Puts back what the dash was before `take`; nothing if nothing was taken or someone else has written it since. */
    giveBack(): void {
        const saved = this.#saved;
        const applied = this.#applied;
        this.#saved = null;
        this.#applied = null;
        if (!saved || !applied) return;
        const now = this.#port.read();
        if (!same(now, applied)) return;
        if (now.visible !== saved.visible) this.#port.setVisible(saved.visible);
        if (now.height !== saved.height) this.#port.setHeight(saved.height);
    }
}

/** `ExtensionState` ACTIVE, DEACTIVATING, ACTIVATING (`misc/extensionUtils.js`). */
const HOLDING_STATES: readonly unknown[] = [1, 7, 8];

/**
 * Another dock (Ubuntu Dock, Dash to Dock) has the overview's dash: one of
 * `states` (their extension states) is from the start of its enable to the
 * end of its disable. It swaps its own dash in as the overview's then, so
 * `Main.overview.dash` is not the shell's, and ours leaves the dash alone.
 */
export function dashHeldElsewhere(states: readonly unknown[]): boolean {
    return states.some(s => HOLDING_STATES.includes(s));
}

/**
 * Where the overview is: closed, closing (its close animation running), or
 * open (or opening) on the window picker or the app grid.
 */
export type OverviewPage = 'closed' | 'closing' | 'windows' | 'apps';

/**
 * One shell call: open the overview (on the app grid), close it, switch its
 * page by the Show Apps button, or open the app grid once a close in
 * progress has ended (`AppGridAfterClose`).
 */
export type OverviewStep =
    | {kind: 'none'}
    | {kind: 'show'}
    | {kind: 'show-apps'}
    | {kind: 'show-apps-after-close'}
    | {kind: 'hide'}
    | {kind: 'apps-button'; checked: boolean};

/**
 * The Show Apps tile, as Launchpad: opens the app grid from the desktop or
 * the window picker, and from an overview that is closing (it may have
 * just been closed by this tile). On the app grid a click (`toggle`)
 * closes the overview; the tile menu's Open leaves it open.
 */
export function showAppsStep(page: OverviewPage, toggle: boolean): OverviewStep {
    switch (page) {
    case 'closed': return {kind: 'show-apps'};
    case 'closing': return {kind: 'show-apps-after-close'};
    case 'windows': return {kind: 'apps-button', checked: true};
    case 'apps': return toggle ? {kind: 'hide'} : {kind: 'none'};
    }
}

/**
 * Show All Windows (an app's menu): the plain window picker, from wherever
 * the overview is. `show()` while it is closing opens it again on the
 * window picker once the close ends.
 */
export function showAllWindowsStep(page: OverviewPage): OverviewStep {
    switch (page) {
    case 'closed':
    case 'closing': return {kind: 'show'};
    case 'windows': return {kind: 'none'};
    case 'apps': return {kind: 'apps-button', checked: false};
    }
}

/** The overview, as `AppGridAfterClose` uses it. */
export interface AfterClosePort {
    /** Calls `handler` on the overview's `hidden` until the returned function is called. */
    onHidden(handler: () => void): () => void;
    /** Calls `run` once from the main loop (after the signal emission in progress), unless the returned function is called first. */
    later(run: () => void): () => void;
    page(): OverviewPage;
    /** `Main.overview.showApps()`. */
    showApps(): void;
}

/**
 * Opens the app grid once a close of the overview in progress has ended.
 * `showApps()` during the close animation does not do it: the shell only
 * notes the request and reopens the overview on the window picker when the
 * close ends (`Overview._hideDone`). So this waits for `hidden`, and from
 * the main loop after it (not inside the shell's emission) opens the app
 * grid, unless the overview has been opened again meanwhile. One request
 * at a time; `cancel` drops it (teardown).
 */
export class AppGridAfterClose {
    readonly #port: AfterClosePort;
    /** Releases what the request in progress holds: the `hidden` handler, then the main-loop call. */
    #release: (() => void) | null = null;

    constructor(port: AfterClosePort) {
        this.#port = port;
    }

    get pending(): boolean {
        return this.#release !== null;
    }

    request(): void {
        if (this.#release) return;
        const disconnect = this.#port.onHidden(() => {
            disconnect();
            this.#release = this.#port.later(() => {
                this.#release = null;
                if (this.#port.page() === 'closed') this.#port.showApps();
            });
        });
        this.#release = disconnect;
    }

    cancel(): void {
        const release = this.#release;
        this.#release = null;
        release?.();
    }
}
