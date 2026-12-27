/**
 * Coalescing a stacked folder's file-monitor events into re-reads (DK-45,
 * from P0.2's measurements), so a file being written (a download in
 * progress) does not re-read the folder on every write.
 *
 * Two classes of change, each with a quiet period (restarted by every
 * event of its class) and a maximum delay (from its first event not yet
 * shown):
 *
 *   structure  a child created, deleted, moved in or out, renamed; any
 *              event on the folder itself but its deletion
 *              (250 ms quiet, 1000 ms max)
 *   content    a child written, closed after writing, or its attributes
 *              changed (1000 ms quiet, 5000 ms max). A child closed after
 *              writing (`changes-done`) counts under every sort: what is
 *              shown can change with its content (a file without an
 *              extension created empty and written slowly changes kind,
 *              icon and pile face), and it comes once per file finished,
 *              never once per write. Writes and attribute changes count
 *              only while the stack sorts by Date Modified
 *              (`countContent`), otherwise they are dropped
 *
 * Each class runs on its own timers, so content never delays a pending
 * structure flush; with both pending the earlier deadline wins and one
 * flush clears both. The folder itself deleted (`folder-gone`) flushes at
 * once: the stack shows it missing straight away.
 *
 * Pure logic over an injected timer (`Timer`), like `label-timer.ts`. The
 * shell layer maps each `Gio.FileMonitorEvent` with `monitorEventKind`.
 */

import type {Timer} from '../../cabbie/debounce.js';
import {
    STACK_CONTENT_MAX_DELAY, STACK_CONTENT_QUIET, STACK_STRUCTURE_MAX_DELAY, STACK_STRUCTURE_QUIET,
} from '../tuning.js';

/**
 * A change in a stacked folder, as plain data. Children: `created`,
 * `deleted`, `changed` (written), `changes-done` (the writer closed it),
 * `attribute-changed` (dates, permissions), `moved-in`, `moved-out`,
 * `renamed`. The folder itself: `folder-gone` (deleted, moved away or
 * unmounted), `folder-created` (it is back), `folder-changed` (anything
 * else, e.g. its permissions).
 */
export type FolderEventKind =
    | 'created' | 'deleted' | 'changed' | 'changes-done' | 'attribute-changed'
    | 'moved-in' | 'moved-out' | 'renamed' | 'folder-created' | 'folder-changed' | 'folder-gone';

export const FOLDER_EVENT_KINDS: readonly FolderEventKind[] = [
    'created', 'deleted', 'changed', 'changes-done', 'attribute-changed',
    'moved-in', 'moved-out', 'renamed', 'folder-created', 'folder-changed', 'folder-gone',
];

export type ChangeClass = 'structure' | 'content';

/** The class of `kind`; `folder-gone` is neither (it flushes at once). */
export function changeClass(kind: FolderEventKind): ChangeClass | null {
    switch (kind) {
    case 'changed':
    case 'changes-done':
    case 'attribute-changed':
        return 'content';
    case 'folder-gone':
        return null;
    default:
        return 'structure';
    }
}

/** `Gio.FileMonitorEvent` names, as the shell layer passes them (lower case, dashes). */
export type MonitorEventName =
    | 'changed' | 'changes-done-hint' | 'deleted' | 'created' | 'attribute-changed'
    | 'pre-unmount' | 'unmounted' | 'moved' | 'renamed' | 'moved-in' | 'moved-out';

/**
 * The change a monitor event stands for. `onFolder`: the event's file is
 * the monitored folder itself. Null for an event that changes nothing
 * shown (`pre-unmount`: `unmounted` follows).
 */
export function monitorEventKind(event: MonitorEventName, onFolder: boolean): FolderEventKind | null {
    if (event === 'pre-unmount') return null;
    if (event === 'unmounted') return 'folder-gone';
    if (onFolder) {
        if (event === 'deleted' || event === 'moved-out') return 'folder-gone';
        if (event === 'created' || event === 'moved-in') return 'folder-created';
        return 'folder-changed';
    }
    switch (event) {
    case 'changes-done-hint': return 'changes-done';
    case 'moved': return 'renamed';
    default: return event;
    }
}

/** What one flush covers. */
export interface CoalescedChanges {
    /** Events counted since the last flush (dropped content events left out). */
    count: number;
    /** Their kinds, each once, in `FOLDER_EVENT_KINDS` order. */
    kinds: FolderEventKind[];
}

export interface ClassTiming {
    quiet: number;
    maxDelay: number;
}

export interface CoalesceTiming {
    structure: ClassTiming;
    content: ClassTiming;
}

export const DEFAULT_TIMING: Readonly<CoalesceTiming> = {
    structure: {quiet: STACK_STRUCTURE_QUIET, maxDelay: STACK_STRUCTURE_MAX_DELAY},
    content: {quiet: STACK_CONTENT_QUIET, maxDelay: STACK_CONTENT_MAX_DELAY},
};

interface Pending {
    quiet: number | null;
    max: number | null;
    count: number;
    kinds: Set<FolderEventKind>;
}

const idle = (): Pending => ({quiet: null, max: null, count: 0, kinds: new Set()});

function checkTiming(t: ClassTiming, name: string): void {
    if (!(t.quiet > 0) || !(t.maxDelay >= t.quiet)) throw new RangeError(`bad ${name} timing ${t.quiet}/${t.maxDelay}`);
}

export class FolderChangeCoalescer {
    readonly #timer: Timer;
    readonly #flush: (changes: CoalescedChanges) => void;
    readonly #timing: CoalesceTiming;
    #pending: Record<ChangeClass, Pending> = {structure: idle(), content: idle()};
    #countContent: boolean;
    #destroyed = false;

    /** `countContent`: every content event counts (the stack sorts by Date Modified); otherwise only `changes-done`. */
    constructor(timer: Timer, flush: (changes: CoalescedChanges) => void, countContent: boolean,
        timing: CoalesceTiming = DEFAULT_TIMING) {
        checkTiming(timing.structure, 'structure');
        checkTiming(timing.content, 'content');
        this.#timer = timer;
        this.#flush = flush;
        this.#countContent = countContent;
        this.#timing = timing;
    }

    get countContent(): boolean {
        return this.#countContent;
    }

    /**
     * Turning content off drops the content changes waiting, unless a file
     * finished writing is among them (it counts under every sort); structure
     * ones keep their timers.
     */
    set countContent(on: boolean) {
        this.#countContent = on;
        if (!on && !this.#pending.content.kinds.has('changes-done')) this.#clear('content');
    }

    /** One monitor event. Ignored after `destroy`, and for writes and attribute changes while content is not counted. */
    event(kind: FolderEventKind): void {
        if (this.#destroyed) return;
        const cls = changeClass(kind);
        if (cls === 'content' && kind !== 'changes-done' && !this.#countContent) return;
        if (cls === null) {
            this.#pending.structure.count++;
            this.#pending.structure.kinds.add(kind);
            this.flushNow();
            return;
        }
        const p = this.#pending[cls];
        const t = this.#timing[cls];
        p.count++;
        p.kinds.add(kind);
        if (p.quiet !== null) this.#timer.cancel(p.quiet);
        p.quiet = this.#timer.schedule(t.quiet, () => {
            p.quiet = null;
            this.flushNow();
        });
        p.max ??= this.#timer.schedule(t.maxDelay, () => {
            p.max = null;
            this.flushNow();
        });
    }

    /** Flushes both classes now if anything is waiting. */
    flushNow(): void {
        const {structure, content} = this.#pending;
        const count = structure.count + content.count;
        if (count === 0) return;
        const kinds = FOLDER_EVENT_KINDS.filter(k => structure.kinds.has(k) || content.kinds.has(k));
        this.cancel();
        // State is cleared first: an event the flush itself causes starts a new batch.
        this.#flush({count, kinds});
    }

    /** Forgets waiting changes without flushing (the folder is read from scratch anyway). */
    cancel(): void {
        this.#clear('structure');
        this.#clear('content');
    }

    /** Cancels and ignores every later event (the monitor is going away). */
    destroy(): void {
        this.cancel();
        this.#destroyed = true;
    }

    /** Changes are waiting for a flush. */
    get pending(): boolean {
        return this.#pending.structure.count + this.#pending.content.count > 0;
    }

    #clear(cls: ChangeClass): void {
        const p = this.#pending[cls];
        if (p.quiet !== null) this.#timer.cancel(p.quiet);
        if (p.max !== null) this.#timer.cancel(p.max);
        this.#pending[cls] = idle();
    }
}
