/**
 * What the shell-side window actions do to windows, and the window state
 * reported to `efny-menubar`.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * `Win` is the slice of Meta.Window these items use.
 */

/** The slice of Meta.Window window actions use. */
export interface Win {
    minimize(): void;
    unminimize(): void;
    maximize(): void;
    unmaximize(): void;
    is_maximized(): boolean;
    is_above(): boolean;
    make_above(): void;
    unmake_above(): void;
    is_on_all_workspaces(): boolean;
    stick(): void;
    unstick(): void;
    is_fullscreen(): boolean;
    make_fullscreen(): void;
    unmake_fullscreen(): void;
    change_workspace(workspace: unknown): void;
    move_to_monitor(monitor: number): void;
    activate(time: number): void;
    delete(time: number): void;
    get_workspace(): {index(): number} | null;
    get_monitor(): number;
    get_id(): number;
    get_window_type(): number;
    is_skip_taskbar(): boolean;
    is_attached_dialog(): boolean;
    is_override_redirect(): boolean;
    can_minimize(): boolean;
}

/**
 * The slice of Shell.App Quit uses. These read plain fields and cannot
 * assert, window-backed apps included (shell-app.c, GNOME Shell 50.1);
 * no accessor that can assert (get_name and the like) is part of it.
 */
export interface App {
    is_window_backed(): boolean;
    get_state(): number;
    request_quit(): boolean;
}

/** The rest of the shell the items reach. */
export interface WinEnv {
    /** Every window of the focused app. */
    appWindows(): Win[];
    /** Every window the shell manages, of every app. */
    allWindows(): Win[];
    /**
     * The app the shell tracks `win` under (Shell.WindowTracker
     * get_window_app), null for none. Compared by identity only.
     */
    appOf(win: Win): App | null;
    /** Meta.WindowType.NORMAL. */
    normalWindowType: number;
    /** Shell.AppState.RUNNING. */
    runningAppState: number;
    workspace(index: number): {activate(time: number): void} | null;
    now(): number;
}

export type WindowAct =
    | {kind: 'minimize'}
    | {kind: 'toggle-maximize'}
    | {kind: 'toggle-above'}
    | {kind: 'toggle-sticky'}
    | {kind: 'toggle-fullscreen'}
    | {kind: 'workspace'; index: number}
    | {kind: 'monitor'; index: number}
    | {kind: 'hide-app'}
    /** Minimizes the other apps' windows (builtin `hide-others`). */
    | {kind: 'hide-others'}
    | {kind: 'show-all'}
    | {kind: 'quit-app'}
    /** Closes the window the bar shows (builtin `close-window`). */
    | {kind: 'close-window'};

/** The focused window's state, as sent to `efny-menubar`. */
export interface WindowFacts {
    maximized: boolean;
    above: boolean;
    sticky: boolean;
    fullscreen: boolean;
    workspaceCount: number;
    /** Null when the window is on no single workspace. */
    workspaceIndex: number | null;
    monitorCount: number;
    monitorIndex: number;
}

export function readWindowFacts(win: Win, workspaceCount: number, monitorCount: number): WindowFacts {
    const ws = win.get_workspace();
    return {
        maximized: win.is_maximized(),
        above: win.is_above(),
        sticky: win.is_on_all_workspaces(),
        fullscreen: win.is_fullscreen(),
        workspaceCount,
        workspaceIndex: ws ? ws.index() : null,
        monitorCount,
        monitorIndex: win.get_monitor(),
    };
}

/** Runs `act` on the window `win` (or all the app's windows). */
export function performWindowAct(act: WindowAct, win: Win, env: WinEnv): void {
    switch (act.kind) {
        case 'minimize':
            win.minimize();
            break;
        case 'toggle-maximize':
            if (win.is_maximized()) win.unmaximize();
            else win.maximize();
            break;
        case 'toggle-above':
            if (win.is_above()) win.unmake_above();
            else win.make_above();
            break;
        case 'toggle-sticky':
            if (win.is_on_all_workspaces()) win.unstick();
            else win.stick();
            break;
        case 'toggle-fullscreen':
            if (win.is_fullscreen()) win.unmake_fullscreen();
            else win.make_fullscreen();
            break;
        case 'workspace': {
            const ws = env.workspace(act.index);
            if (ws) {
                win.change_workspace(ws);
                ws.activate(env.now());
            }
            break;
        }
        case 'monitor':
            win.move_to_monitor(act.index);
            break;
        case 'hide-app':
            for (const w of env.appWindows()) w.minimize();
            break;
        case 'show-all':
            for (const w of env.appWindows()) {
                w.unminimize();
                w.activate(env.now());
            }
            break;
        case 'hide-others':
            for (const w of otherAppWindows(win, env)) w.minimize();
            break;
        case 'quit-app':
            if (!requestQuit(env.appOf(win), env)) {
                for (const w of env.appWindows()) w.delete(env.now());
            }
            break;
        case 'close-window':
            win.delete(env.now());
            break;
    }
}

/**
 * The windows Hide Others minimizes: every normal window of every app
 * other than the one `focused` belongs to. A window is the focused app's
 * when Hide would minimize it too (`env.appWindows()`, matched by window
 * id) or the shell tracks it under the same Shell.App object as `focused`;
 * no app is ever asked its name or id, so window-backed apps are safe.
 * Left alone: skip-taskbar windows, attached modal dialogs, override-
 * redirect windows, windows that cannot be minimized and every window
 * type but normal.
 */
export function otherAppWindows(focused: Win, env: WinEnv): Win[] {
    const own = new Set(env.appWindows().map(w => w.get_id()));
    own.add(focused.get_id());
    const ownApp = env.appOf(focused);
    return env.allWindows().filter(w =>
        !own.has(w.get_id()) &&
        w.get_window_type() === env.normalWindowType &&
        !w.is_skip_taskbar() &&
        !w.is_attached_dialog() &&
        !w.is_override_redirect() &&
        w.can_minimize() &&
        (ownApp === null || env.appOf(w) !== ownApp));
}

/**
 * Asks `app` to quit with Shell.App.request_quit, which activates the
 * app's exported `app.quit` action when it has one and otherwise closes
 * its windows. Only for an app that has a desktop file (not window-backed)
 * and is running; request_quit itself returns false for any other state.
 * False when it was not asked or does not support it: the caller closes
 * the windows itself.
 */
export function requestQuit(app: App | null, env: Pick<WinEnv, 'runningAppState'>): boolean {
    if (app === null || app.is_window_backed()) return false;
    if (app.get_state() !== env.runningAppState) return false;
    return app.request_quit() === true;
}
