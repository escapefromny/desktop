/**
 * Which of several calls in flight is the newest (S1-8).
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 *
 * The daemon answers FocusChanged without holding a lock while it asks the
 * app, so a slow app's reply can arrive after the reply to a later focus
 * change. Each call takes a ticket; a reply acts only while its ticket
 * is still the newest, so a stale reply never schedules a retry for a
 * window that has lost focus.
 */
export class Latest {
    #newest = 0;

    /** A ticket for a call made now: every earlier ticket is stale. */
    next(): number {
        return ++this.#newest;
    }

    /** Makes every ticket handed out so far stale, without a new call. */
    invalidate(): void {
        this.#newest++;
    }

    /** Whether no call was made, nor invalidated, since `ticket`. */
    isCurrent(ticket: number): boolean {
        return ticket === this.#newest;
    }

    /**
     * Takes a ticket, then makes `call`, and acts on its outcome only while
     * that ticket is still current: `onReply` with the reply, or `onError`
     * if the call fails or `onReply` throws. A stale outcome, reply or
     * failure, goes to `onStale` (if given) and nothing else. The ticket is
     * taken before `call` runs, so a call made from inside `onReply`
     * supersedes this one.
     *
     * The returned promise settles once the outcome was handled; it rejects
     * only if `onError` or `onStale` throws.
     */
    run<T>(
        call: () => Promise<T>,
        onReply: (reply: T) => void,
        onError: (error: unknown) => void,
        onStale?: () => void,
    ): Promise<void> {
        const ticket = this.next();
        const settle = (act: () => void) => {
            if (this.isCurrent(ticket)) act();
            else onStale?.();
        };
        return call().then(
            reply => settle(() => {
                try {
                    onReply(reply);
                } catch (error) {
                    settle(() => onError(error));
                }
            }),
            error => settle(() => onError(error)),
        );
    }
}
