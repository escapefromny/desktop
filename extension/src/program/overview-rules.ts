/**
 * When a program's windows get the pointer while the overview is up, and
 * who holds the overview's place meanwhile.
 *
 * Mutter gives windows no input while the stage has a grab, and the open
 * overview is one. So its grab is let go while the pointer is on a window
 * of ours, or anywhere while a menu of it is open. It cannot be taken
 * again, so once the pointer leaves another one stands in for it.
 *
 * More than one program does this, and not all from the same extension, so
 * the stand-in is one they all know of (`shared`): it is let go by whoever
 * the pointer goes to, whoever took it. Pure.
 */

export interface Grab {
    dismiss(): void;
}

/** What all of our programs share. `holder` is the one the pointer went to last. */
export interface SharedGrab {
    standIn: Grab | null;
    holder: unknown;
}

/** Kept on the shell's `global`, by a name the dock's host knows as well. */
export function sharedGrab(on: object): SharedGrab {
    return (on as {efnyOverview?: SharedGrab}).efnyOverview ??= {standIn: null, holder: null};
}

/** Clutter's masks of the first three buttons: one is down. */
const BUTTONS = (1 << 8) | (1 << 9) | (1 << 10);

export interface OverviewPorts {
    shared: SharedGrab;
    /** The overview's own grab, or null if it has none. */
    overviewGrab(): Grab | null;
    /** Takes a grab in its place. */
    grab(): Grab;
    /** `Main.modalCount`: 1 is the overview alone. More is a dialog over it, which keeps its own. */
    modals(): number;
}

/** One program's part in it. */
export class OverviewPointer {
    #out = false;
    #touched = false;

    constructor(readonly ports: OverviewPorts) {}

    /** The pointer is ours: windows have input. */
    get out(): boolean {
        return this.#out;
    }

    /** The overview's own grab was let go, and is not coming back. */
    get touched(): boolean {
        return this.#touched;
    }

    /** The pointer moved, with these modifiers; `mine` if it is on us. True if that changed something. */
    follow(mods: number, mine: boolean): boolean {
        // Nothing changes under a press or a drag.
        if (mods & BUTTONS || mine === this.#out) return false;
        if (!mine) {
            this.leave();
            return true;
        }
        const {shared} = this.ports;
        const own = this.ports.overviewGrab();
        if (!own || this.ports.modals() !== 1) return false;
        own.dismiss();
        shared.standIn?.dismiss();
        shared.standIn = null;
        shared.holder = this;
        this.#out = this.#touched = true;
        return true;
    }

    /** The pointer is no longer ours. */
    leave(): void {
        if (!this.#out) return;
        this.#out = false;
        const {shared} = this.ports;
        // Another may have it already: then the windows keep their input.
        if (shared.holder !== this) return;
        shared.standIn?.dismiss();
        shared.standIn = this.ports.grab();
    }

    /** This program is tearing down: release shared grab state only if it touched the overview grab. */
    detach(): boolean {
        if (!this.#touched) {
            this.#out = false;
            return false;
        }
        this.end();
        return true;
    }

    /** The overview is gone. */
    end(): void {
        const {shared} = this.ports;
        shared.standIn?.dismiss();
        shared.standIn = null;
        shared.holder = null;
        this.#out = this.#touched = false;
    }
}
