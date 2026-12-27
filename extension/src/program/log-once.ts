/**
 * The host's log: the first event of each class is logged, the rest are
 * counted, so a misbehaving program cannot fill the shell's journal. Pure.
 */

export class LogOnce {
    readonly #log: (message: string) => void;
    readonly #counts = new Map<string, number>();

    /** `prefix` starts every line. */
    constructor(log: (message: string) => void, readonly prefix: string) {
        this.#log = log;
    }

    /** Logs `text` if this is the first `kind`; counts it either way. True when it logged. */
    once(kind: string, text: string | (() => string)): boolean {
        const n = (this.#counts.get(kind) ?? 0) + 1;
        this.#counts.set(kind, n);
        if (n > 1) return false;
        this.line(typeof text === 'string' ? text : text());
        return true;
    }

    /** Logs always: for events that happen a bounded number of times (a start, a death). */
    line(text: string): void {
        try {
            this.#log(`${this.prefix} ${text}`);
        } catch {
            // Nothing to tell it with.
        }
    }

    /**
     * `run` for a handler the shell calls (a signal, a drag): what it throws
     * is logged once as `kind` (`<what> failed: <error>`) and goes no further,
     * and `otherwise` is returned in place of its result.
     */
    guard<A extends unknown[]>(kind: string, what: string, run: (...args: A) => void): (...args: A) => void;
    guard<A extends unknown[], R>(kind: string, what: string, run: (...args: A) => R, otherwise: R): (...args: A) => R;
    guard<A extends unknown[], R>(kind: string, what: string, run: (...args: A) => R, otherwise?: R): (...args: A) => R | undefined {
        return (...args: A) => {
            try {
                return run(...args);
            } catch (e) {
                this.once(kind, () => `${what} failed: ${e}`);
                return otherwise;
            }
        };
    }

    /** How many times `kind` happened. */
    count(kind: string): number {
        return this.#counts.get(kind) ?? 0;
    }
}
