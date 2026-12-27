/**
 * How often the host reads the program's stdout (pipe-reader.ts): a read
 * starts at least READ_GAP_MS after the last one started, so a program
 * that writes a byte or a line at a time has its writes taken together
 * instead of costing the shell a main-loop dispatch, and its garbage, for
 * each. A program that writes rarely is read at once: its read has been
 * waiting since long before. The gap still lets READ_BYTES through every
 * READ_GAP_MS, 16 MiB a second, so a flood of bytes reaches the session's
 * byte budget (session.ts) and ends as a flood.
 *
 * Pure.
 */

/** The most read from the pipe at once (one pipe's worth), and the reader's whole buffer. */
export const READ_BYTES = 64 * 1024;

/** The least time between the starts of two reads. */
export const READ_GAP_MS = 4;

/** How long to wait before the next read, the last one having started at `lastStart` (ms). */
export function readDelay(lastStart: number, now: number): number {
    const since = now - lastStart;
    return since >= READ_GAP_MS || since < 0 ? 0 : READ_GAP_MS - since;
}
