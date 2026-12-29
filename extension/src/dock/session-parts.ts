/**
 * The pieces of a dock program session that stand apart from its state
 * machine (`session.ts`): how an exit reads, the per-second budgets, and
 * the log excerpt of a rejected line.
 *
 * Pure: no `gi://` imports.
 */

import type {SessionEvents, Verdict} from '../program/session.js';
import type {ExitStatus, Timers, Wire} from '../program/types.js';
import {LOG_EXCERPT_BYTES, MAX_LINE_BYTES, PROGRAM_EXIT_PROTOCOL} from './protocol.js';
import type {ProgramMessage} from './protocol-program.js';

export type {ExitStatus, Timers, Wire} from '../program/types.js';
export type {Verdict} from '../program/session.js';
export type DockSessionEvents = SessionEvents<ProgramMessage>;

/** Messages a second beyond which the rest are dropped (logged once). */
export const MAX_MESSAGES_PER_SECOND = 100;

/**
 * Commands a second that make the shell do something, past which the rest
 * are dropped (logged once), and which, sustained, are a flood: a death.
 */
export const MAX_COMMANDS_PER_SECOND = 20;

/**
 * The messages MAX_COMMANDS_PER_SECOND counts: those the host carries out
 * on the shell (`actions-shell.ts`). `ask-menu` and `enter-folder` only
 * make the host answer the program, within the message budget and queue.
 */
export const SHELL_COMMANDS: ReadonlySet<ProgramMessage['type']> = new Set([
    'click', 'drop-files', 'command', 'open-item', 'show-folder', 'show-apps', 'arrange', 'remove',
] as const);

/** Bytes a second the program may write. */
export const MAX_BYTES_PER_SECOND = 2 * MAX_LINE_BYTES;

/** Seconds running over a budget that make a flood a death. */
export const FLOOD_SECONDS = 2;

const excerptDecoder = new TextDecoder('utf-8', {fatal: false});

/** At most LOG_EXCERPT_BYTES of a line, quoted, for a log line. */
export function excerpt(bytes: Uint8Array | null): string {
    if (!bytes) return '(not kept)';
    const head = excerptDecoder.decode(bytes.subarray(0, LOG_EXCERPT_BYTES));
    return JSON.stringify(head) + (bytes.length > LOG_EXCERPT_BYTES ? '…' : '');
}

/** Why a program that exited on its own ended (PROTOCOL.md: status 3 is unfit). */
export function exitVerdict(status: ExitStatus): Verdict {
    if (status.code === PROGRAM_EXIT_PROTOCOL) {
        return {kind: 'unfit', reason: `it exited with status ${PROGRAM_EXIT_PROTOCOL}: it does not take this host's hello`};
    }
    if (status.code !== null) return {kind: 'death', reason: `it exited with status ${status.code}`};
    if (status.signal !== null) return {kind: 'death', reason: `it was killed by signal ${status.signal}`};
    return {kind: 'death', reason: 'it exited'};
}

/** What a budget makes of one more message, or of more bytes. */
export type Admission = 'admit' | 'drop' | 'flood';

/**
 * Counts what comes in windows of a second, each from the first arrival
 * after the last one ended: past `limit` it is to be dropped, and the
 * arrival that takes the FLOOD_SECONDS-th window running past it is a
 * flood. A window running on from one that went over starts within a
 * second of its end; a quiet second between them starts the count again.
 */
export class RateBudget {
    #second = 0;
    #used = 0;
    /** Windows running, this one included once it is over, that went over. */
    #overRun = 0;

    constructor(readonly limit: number) {}

    admit(now: number, amount = 1): Admission {
        if (now - this.#second >= 1000) {
            const wasOver = this.#used > this.limit;
            if (!wasOver || now - this.#second >= 2000) this.#overRun = 0;
            this.#second = now;
            this.#used = 0;
        }
        const before = this.#used;
        this.#used += amount;
        if (this.#used <= this.limit) return 'admit';
        if (before <= this.limit) this.#overRun++;
        return this.#overRun >= FLOOD_SECONDS ? 'flood' : 'drop';
    }
}
