/**
 * Coexistence with the other dock extensions (DK-8): what to turn off,
 * turn back on and record, given whether our dock is on, the other docks'
 * states and the record in `dock-replaced-docks`.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * The shell layer (coexist.ts) reads the states, applies the plan through
 * `Main.extensionManager` and writes the record.
 *
 * The rules:
 * - While our dock is on, every other dock that is enabled is disabled and
 *   recorded. A recorded dock that is still off stays off and recorded.
 * - While our dock is off, every recorded dock that is still off is enabled
 *   again; the record is emptied of it. A recorded dock that is already on
 *   (the user turned it on) is dropped.
 * - A dock that is not installed is never touched and is dropped from the
 *   record (there is nothing to restore). A dock whose enabled state cannot
 *   be changed (locked-down settings) is not touched: it is not recorded
 *   when on, and stays recorded when off, for a later try.
 * - When the user turns another dock on by hand while ours is on, ours is
 *   switched off (macOS has one dock; the user's latest choice wins), and
 *   the rules above then restore whatever else was recorded.
 * - Stopping because the session left user mode (lock screen) or because
 *   the shell re-orders extensions (it disables and re-enables every
 *   extension enabled after one it disables) restores nothing; the next
 *   start reconciles.
 */

/** The dock extensions ours replaces. */
export const OTHER_DOCKS: readonly string[] = ['ubuntu-dock@ubuntu.com', 'dash-to-dock@micxgx.gmail.com'];

/**
 * GNOME Shell 50.1's `ExtensionState.DEACTIVATING` (misc/extensionUtils.js):
 * the state the shell puts an extension in before it calls its `disable()`
 * for good. The `@girs` 49 typings call it `DISABLING`, a name 50.1 does
 * not have, so the value is spelled out here.
 */
export const STATE_DEACTIVATING = 7;

export interface OtherDock {
    uuid: string;
    /** Known to the extension manager. */
    installed: boolean;
    /** In the user's enabled set (the manager's `enabled` flag). */
    enabled: boolean;
    /** The enabled/disabled settings are writable (the manager's `canChange`). */
    canChange: boolean;
}

export interface Plan {
    /** UUIDs to `disableExtension`, after the record is written. */
    disable: string[];
    /** UUIDs to `enableExtension`. */
    enable: string[];
    /** The record to keep in `dock-replaced-docks`. */
    record: string[];
}

/** The record with duplicates and UUIDs of no dock we replace removed. */
export function cleanRecord(record: readonly string[]): string[] {
    const out: string[] = [];
    for (const uuid of record) {
        if (OTHER_DOCKS.includes(uuid) && !out.includes(uuid)) out.push(uuid);
    }
    return out;
}

/** What makes the other docks agree with our dock being on or off. */
export function reconcile(oursOn: boolean, docks: readonly OtherDock[], record: readonly string[]): Plan {
    const plan: Plan = {disable: [], enable: [], record: []};
    const kept = cleanRecord(record);
    const byUuid = new Map(docks.map(d => [d.uuid, d]));
    // Recorded docks first, in recorded order.
    for (const uuid of kept) {
        const d = byUuid.get(uuid);
        if (!d?.installed || d.enabled) continue;
        if (oursOn || !d.canChange) plan.record.push(uuid);
        else plan.enable.push(uuid);
    }
    if (oursOn) {
        for (const uuid of OTHER_DOCKS) {
            const d = byUuid.get(uuid);
            if (!d?.installed || !d.enabled || !d.canChange) continue;
            plan.disable.push(uuid);
            if (!plan.record.includes(uuid)) plan.record.push(uuid);
        }
    }
    return plan;
}

/** True when the plan changes nothing. */
export function isNoop(plan: Plan, record: readonly string[]): boolean {
    return plan.disable.length === 0 && plan.enable.length === 0 && sameList(plan.record, record);
}

export function sameList(a: readonly string[], b: readonly string[]): boolean {
    return a.length === b.length && a.every((v, i) => v === b[i]);
}

/**
 * True when the shell runs our extension's session mode (GNOME runs an
 * extension with no `session-modes` in `user` and in modes whose parent is
 * `user`, such as Ubuntu's `ubuntu`). On the lock screen (`unlock-dialog`)
 * and the login screen it is false.
 */
export function isUserSession(currentMode: unknown, parentMode: unknown): boolean {
    return currentMode === 'user' || parentMode === 'user';
}

export type StopKind =
    /** The user disabled the extension (or all extensions): restore. */
    | 'user'
    /** The session left user mode (lock screen): keep the record. */
    | 'session'
    /** The shell disables and re-enables us around another extension: keep. */
    | 'reorder';

/**
 * Why the extension is being disabled. `ourState` is our extension's state
 * in the manager when `disable()` runs: the shell sets DEACTIVATING before
 * disabling it for good, and leaves it ACTIVE when it only disables and
 * re-enables it to keep the enable order (extensionSystem.js
 * `_callExtensionDisable`).
 */
export function stopKind(ourState: unknown, userSession: boolean): StopKind {
    if (!userSession) return 'session';
    return ourState === STATE_DEACTIVATING ? 'user' : 'reorder';
}

/**
 * True when a dock went from disabled to enabled while ours is on: the user
 * turned it on (ours never enables another dock while ours is on). A dock
 * not seen before (`before` undefined) is not a turn-on; the next reconcile
 * turns it off like any enabled dock.
 */
export function userTurnedOn(oursOn: boolean, before: boolean | undefined, now: boolean): boolean {
    return oursOn && before === false && now;
}
