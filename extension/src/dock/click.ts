/**
 * What a primary click on a dock item does (plan "Behaviour", DK-9).
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * The shell layer gathers the facts, asks `clickAction`, and carries the
 * answer out through `performClick`. The right-click menu (and Trash's
 * menu) is not decided here.
 */

import type {DockItem} from './model.js';

export type AppState = 'stopped' | 'starting' | 'running';

export interface AppClickFacts {
    state: AppState;
    /** The app owns the focused window. */
    focused: boolean;
    /**
     * The app's normal windows (skip-taskbar windows left out) by a stable
     * id that grows with creation order, so cycling visits each in turn.
     */
    windows: readonly number[];
    /** The focused window's id, if it is one of `windows`. */
    focusedWindow: number | null;
}

export type ClickAction =
    | {kind: 'launch'}
    | {kind: 'activate'}
    | {kind: 'focus-window'; window: number}
    | {kind: 'show-app-grid'}
    | {kind: 'open-trash'}
    | {kind: 'none'};

/**
 * The window after the focused one in creation order, wrapping round.
 * With no focused window among them, the first.
 */
export function nextWindow(windows: readonly number[], focused: number | null): number | null {
    if (windows.length === 0) return null;
    const sorted = [...windows].sort((a, b) => a - b);
    if (focused === null) return sorted[0];
    const at = sorted.indexOf(focused);
    if (at === -1) return sorted[0];
    return sorted[(at + 1) % sorted.length];
}

export function appClickAction(facts: AppClickFacts): ClickAction {
    if (facts.state === 'stopped') return {kind: 'launch'};
    // Starting, or running without a window yet: activating is harmless
    // and is what the shell's own dash does.
    if (!facts.focused || facts.windows.length === 0) return {kind: 'activate'};
    // Focused with one window: nothing, as macOS.
    if (facts.windows.length === 1) return {kind: 'none'};
    const next = nextWindow(facts.windows, facts.focusedWindow);
    return next === null ? {kind: 'none'} : {kind: 'focus-window', window: next};
}

/**
 * `appFacts` is asked only for app items. Show Apps toggles the app grid;
 * what that means for each overview state is `showAppsStep`'s
 * (`overview-model.ts`). The dock stays shown in the overview (DK-25), and
 * a click on an app there leaves it for that app: the focused app with one
 * window is activated (which closes the overview) rather than doing nothing.
 */
export function clickAction(item: DockItem, overviewVisible: boolean,
    appFacts: (appId: string) => AppClickFacts): ClickAction {
    switch (item.kind) {
    case 'show-apps':
        return {kind: 'show-app-grid'};
    case 'trash':
        return {kind: 'open-trash'};
    case 'stack':
        // A stack's click opens its view: the dock sends it to the stack view host
        // (`stacks/view-host.ts`) and never asks here.
        return {kind: 'none'};
    case 'app': {
        const action = appClickAction(appFacts(item.appId));
        return overviewVisible && action.kind === 'none' ? {kind: 'activate'} : action;
    }
    default:
        return {kind: 'none'};
    }
}

/** The shell calls that carry a click out. */
export interface ClickEffects {
    /** Launches the app, or raises its most recent window (`Shell.App.activate`). */
    activateApp(): void;
    /** Activates the window, switching workspace if needed, and closes the overview (`Main.activateWindow`). */
    activateWindow(window: number): void;
    showAppGrid(): void;
    hideOverview(): void;
    openTrash(): void;
    /** The dock launched the stopped app (for the opening bounce). */
    launched(): void;
}

/**
 * Carries `action` out. Anything that opens or raises a window closes the
 * overview afterwards, as the shell's own app icons do (`AppIcon.activate`
 * activates, then hides the overview), so the window is not left behind it.
 */
export function performClick(action: ClickAction, effects: ClickEffects): void {
    switch (action.kind) {
    case 'launch':
        effects.activateApp();
        effects.hideOverview();
        effects.launched();
        break;
    case 'activate':
        effects.activateApp();
        effects.hideOverview();
        break;
    case 'focus-window':
        effects.activateWindow(action.window);
        break;
    case 'show-app-grid':
        effects.showAppGrid();
        break;
    case 'open-trash':
        effects.openTrash();
        effects.hideOverview();
        break;
    case 'none':
        break;
    }
}
