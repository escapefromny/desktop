/**
 * Which of the program's windows is the dock. Its first top-level window
 * is; anything else it maps (its menus and stack views: popups with a
 * parent) is a popup, lifted with it above the overview but never placed
 * or typed by the host. A dock window that goes away makes room for the
 * next top-level one. Pure.
 */

export type WindowRole = 'dock' | 'popup' | 'other';

/** `owned`: the program's; `haveDock`: the host has its dock window now; `transient`: it has a parent. */
export function roleOf(owned: boolean, haveDock: boolean, transient: boolean): WindowRole {
    if (!owned) return 'other';
    return haveDock || transient ? 'popup' : 'dock';
}
