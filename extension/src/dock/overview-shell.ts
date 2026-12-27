/**
 * The dock in the overview, the shell side; the decisions are in
 * `overview-model.ts`.
 *
 * `OverviewDashSpace` hides `Main.overview.dash` and fixes its height to
 * the dock's resting band at the bottom, so the window picker and the app
 * grid end above our dock. When the dock goes (switched off, the extension
 * disabled, the lock screen included) the dash gets back exactly what it
 * had, on the same actor that was changed.
 *
 * Ubuntu Dock and Dash to Dock swap their own dash in while they are on,
 * so ours never takes the dash while one of them holds it
 * (`dashHeldElsewhere`), takes it once their hold ends, and gives back in
 * `destroy()`.
 */

import type Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OTHER_DOCKS} from './coexist-model.js';
import type {DashPort, OverviewPage, OverviewStep} from './overview-model.js';
import {AppGridAfterClose, DashSpace, dashHeldElsewhere} from './overview-model.js';

/** The overview dash: a Clutter actor with the Show Apps button. */
type OverviewDash = Clutter.Actor & {showAppsButton: {checked: boolean}};

interface OverviewLike {
    isDummy: boolean;
    visibleTarget: boolean;
    animationInProgress: boolean;
    dash: OverviewDash;
}

const overview = () => Main.overview as unknown as OverviewLike;

/** The overview's dash, or null in a dummy overview (whose `dash` getter throws). */
function overviewDash(): OverviewDash | null {
    const o = overview();
    return o.isDummy ? null : o.dash;
}

function portOf(dash: OverviewDash): DashPort {
    return {
        read: () => ({visible: dash.visible, height: dash.natural_height_set ? dash.natural_height : null}),
        setVisible: visible => {
            dash.visible = visible;
        },
        setHeight: height => dash.set_height(height ?? -1),
    };
}

/** Where the overview is (opening counts as open). */
export function overviewPage(): OverviewPage {
    const o = overview();
    if (!o.visibleTarget) return o.animationInProgress ? 'closing' : 'closed';
    return overviewDash()?.showAppsButton.checked ? 'apps' : 'windows';
}

/** Show Apps waiting for the overview's close to end; dropped by `OverviewDashSpace.destroy()`. */
let afterClose: AppGridAfterClose | null = null;

function appGridAfterClose(): AppGridAfterClose {
    afterClose ??= new AppGridAfterClose({
        onHidden: handler => {
            const id = Main.overview.connect('hidden', () => handler());
            return () => Main.overview.disconnect(id);
        },
        later: run => {
            const id = GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
                try {
                    run();
                } catch (e) {
                    log(`[escapefromny] dock: opening the app grid failed: ${e}`);
                }
                return GLib.SOURCE_REMOVE;
            });
            return () => GLib.Source.remove(id);
        },
        page: overviewPage,
        showApps: () => Main.overview.showApps(),
    });
    return afterClose;
}

/** Drops a Show Apps that waits for the overview's close to end. */
function cancelAppGridAfterClose(): void {
    afterClose?.cancel();
    afterClose = null;
}

export function runOverviewStep(step: OverviewStep): void {
    switch (step.kind) {
    case 'show': Main.overview.show(); break;
    case 'show-apps': Main.overview.showApps(); break;
    case 'show-apps-after-close': appGridAfterClose().request(); break;
    case 'hide': Main.overview.hide(); break;
    case 'apps-button': {
        const dash = overviewDash();
        if (dash) dash.showAppsButton.checked = step.checked;
        break;
    }
    case 'none': break;
    }
}

/**
 * The overview dash's space, held for the dock program's band and given
 * back cleanly when the dock goes.
 */
export class OverviewDashSpace {
    readonly #log: (message: string) => void;
    /** Bound to the shell's dash the first time it is taken (never while another dock holds it). */
    #space: DashSpace | null = null;
    readonly #stateId: number;
    /** The dash height for the dock as last shown; null while it is not. */
    #height: number | null = null;

    constructor(log: (message: string) => void) {
        this.#log = log;
        this.#stateId = overview().isDummy ? 0 : Main.extensionManager.connect('extension-state-changed', () => {
            this.#take();
            return undefined;
        });
    }

    /** Holds the dash's space at `height`; null gives it back. */
    set(height: number | null): void {
        this.#height = height;
        if (height === null) this.#giveBack();
        else this.#take();
    }

    destroy(): void {
        if (this.#stateId) Main.extensionManager.disconnect(this.#stateId);
        cancelAppGridAfterClose();
        this.#height = null;
        this.#giveBack();
    }

    #take(): void {
        if (this.#height === null) return;
        try {
            const states = OTHER_DOCKS.map(uuid => (Main.extensionManager.lookup(uuid) as {state?: unknown} | null)?.state);
            if (dashHeldElsewhere(states)) return;
            if (!this.#space) {
                const dash = overviewDash();
                if (!dash) return;
                this.#space = new DashSpace(portOf(dash));
            }
            this.#space.take(this.#height);
        } catch (e) {
            this.#log(`[escapefromny] dock: making room in the overview failed: ${e}`);
        }
    }

    #giveBack(): void {
        try {
            this.#space?.giveBack();
        } catch (e) {
            this.#log(`[escapefromny] dock: restoring the overview dash failed: ${e}`);
        }
    }
}
