/**
 * Has hauk loaded the first time the menu bar is wanted. It then stays until
 * the session ends: turning the menu bar off, or a lock of the screen, which
 * turns the extension off and on, changes nothing.
 */
export class Once {
    #load: () => void;
    #loaded = false;

    constructor(load: () => void) {
        this.#load = load;
    }

    follow(wanted: boolean): void {
        if (!wanted || this.#loaded) return;
        this.#loaded = true;
        this.#load();
    }
}
