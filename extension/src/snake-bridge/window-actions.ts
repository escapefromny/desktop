/**
 * The shell's side of window actions: which windows they act on.
 * What each action does is in `window-acts.ts` (pure, unit tested).
 */

import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import type {App, Win, WinEnv} from './window-acts.js';

/** The focused window, if any. */
export function focusedWindow(): Win | null {
    return (global.display.focus_window as unknown as Win | null) ?? null;
}

/** Every window of the focused window's app, matched by WM class. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function getAppWindows(): any[] {
    const win = global.display.focus_window;
    if (!win) return [];
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const wmClass = (win as any).wm_class;
    if (!wmClass) return [win];

    return global.get_window_actors()
        // eslint-disable-next-line @typescript-eslint/no-explicit-any
        .map((a: any) => a.meta_window)
        // eslint-disable-next-line @typescript-eslint/no-explicit-any
        .filter((w: any) => w && w.wm_class === wmClass);
}

export const shellWinEnv: WinEnv = {
    appWindows: () => getAppWindows() as Win[],
    allWindows: () => global.display.list_all_windows() as unknown as Win[],
    appOf: (win: Win) =>
        (Shell.WindowTracker.get_default().get_window_app(win as unknown as Meta.Window) as unknown as App | null) ?? null,
    normalWindowType: Meta.WindowType.NORMAL,
    runningAppState: Shell.AppState.RUNNING,
    workspace: (index: number) => global.workspace_manager.get_workspace_by_index(index),
    now: () => global.get_current_time(),
};
