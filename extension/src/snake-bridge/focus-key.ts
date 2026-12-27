/**
 * Which focus changes send FocusChanged (M1b-2).
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 *
 * The key is the window: its id, with its GTK unique bus name. Every
 * window of a GtkApplication shares one bus name, and the daemon reads
 * and runs a window's AT-SPI items (`a:`, `n:`) and its `win.*` actions in
 * the window FocusChanged last named, so a second window of the same app
 * must send FocusChanged too, or its items would run in the first. The
 * same window focused again sends nothing; the daemon treats a
 * FocusChanged for the same window and source as a refresh (S1-15), which
 * is what a retry and a MenusChanged refresh send on purpose.
 */

/** A focused window, as FocusChanged describes it. */
export interface FocusedWindow {
    windowId: number;
    busName: string;
}

/** Whether `next` is the window `last` was: the same id and bus name. */
export function sameWindow(last: FocusedWindow | null, next: FocusedWindow): boolean {
    return last !== null && last.windowId === next.windowId && last.busName === next.busName;
}
