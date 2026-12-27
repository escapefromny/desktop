/**
 * Finds the shell's app object for a dock item's app id.
 *
 * A window the window tracker cannot match to a `.desktop` file gets a
 * window-backed app (id `window:N`) that the app system's `lookup_app`
 * does not know: only the running list holds it. So the objects from the
 * last running list are kept and asked first; ids that are not running
 * (pinned favorites) fall back to the lookup.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

export class AppResolver<A> {
    readonly #idOf: (app: A) => string;
    readonly #lookup: (id: string) => A | null;
    #running = new Map<string, A>();

    constructor(idOf: (app: A) => string, lookup: (id: string) => A | null) {
        this.#idOf = idOf;
        this.#lookup = lookup;
    }

    /** Replaces the running apps (from the app system's running list) and returns their ids. */
    setRunning(apps: readonly A[]): string[] {
        this.#running = new Map(apps.map(app => [this.#idOf(app), app]));
        return [...this.#running.keys()];
    }

    /** The running app with this id, else the looked-up one, else null. */
    resolve(id: string): A | null {
        return this.#running.get(id) ?? this.#lookup(id);
    }
}
