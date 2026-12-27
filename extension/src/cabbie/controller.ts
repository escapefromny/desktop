/**
 * The extension's side of cabbie: what to send, and when.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * `index.ts` feeds it GNOME signals and gives it a D-Bus transport.
 */

import {Debouncer, type Timer} from './debounce.js';
import {
    effectiveFocus,
    NO_SOURCE_FOCUS,
    sameFocus,
    SHELL_FOCUS,
    type FocusTuple,
} from './focus.js';
import {
    parseStatus,
    settingVariant,
    toggleView,
    type MacKeysModel,
    type SettingVariant,
    type ToggleView,
} from './status.js';

/** Quiet period before a focus or title change is pushed. */
export const FOCUS_DEBOUNCE_MS = 50;

/** Calls on `com.escapefromny.cabbie1`; every call is NO_AUTO_START. */
export interface CabbieBus {
    setEnabled(enabled: boolean): void;
    setFocus(focus: FocusTuple): void;
    setFeature(name: string, on: boolean): void;
    setSetting(name: string, value: SettingVariant): void;
    /** `Status()`, unpacked to a plain object. */
    status(): Promise<unknown>;
}

export interface ControllerDeps {
    bus: CabbieBus;
    timer: Timer;
    /** The focused window's tuple, or null when no window has focus. */
    readWindowFocus(): FocusTuple | null;
    /** The enable state or the menu model changed. */
    onChanged(): void;
    /** Persist the "Mac keys" preference; its change handler calls `setEnabled`. */
    savePreference(enabled: boolean): void;
    log?(message: string): void;
}

/** The preference last sent to a daemon, and that daemon's unique bus name. */
export interface AppliedPreference {
    owner: string;
    enabled: boolean;
}

export class CabbieController {
    readonly #deps: ControllerDeps;
    readonly #debounce: Debouncer;
    #enabled: boolean;
    #daemonPresent = false;
    #overview = false;
    #locked = false;
    #stopped = false;
    #lastPushed: FocusTuple | null = null;
    #model: MacKeysModel | null = null;
    #statusGeneration = 0;
    #applied: AppliedPreference | null;

    /**
     * `enabled` is the persisted "Mac keys" preference. `applied` is the
     * previous controller's `applied`, kept across an extension disable and
     * enable (a lock), so the same daemon is not sent the preference again.
     */
    constructor(deps: ControllerDeps, enabled: boolean, applied: AppliedPreference | null = null) {
        this.#deps = deps;
        this.#enabled = enabled;
        this.#applied = applied;
        this.#debounce = new Debouncer(deps.timer, FOCUS_DEBOUNCE_MS, () => this.#push());
    }

    get enabled(): boolean {
        return this.#enabled;
    }

    /** Whether cabbie has its bus name. */
    get daemonPresent(): boolean {
        return this.#daemonPresent && !this.#stopped;
    }

    /** The menu model; null while the daemon is absent or not yet read. */
    get model(): MacKeysModel | null {
        return this.#model;
    }

    /** What was last sent to which daemon; hand it to the next controller. */
    get applied(): AppliedPreference | null {
        return this.#applied === null ? null : {...this.#applied};
    }

    /** The enable toggle, from the preference and the daemon's state. */
    get toggle(): ToggleView {
        return toggleView(this.#enabled, this.#model?.enabled ?? null);
    }

    get #pushing(): boolean {
        return this.#enabled && this.#daemonPresent && !this.#stopped;
    }

    /** The "Mac keys" preference changed. */
    setEnabled(enabled: boolean): void {
        if (this.#stopped || enabled === this.#enabled) return;
        this.#enabled = enabled;
        if (this.#daemonPresent) this.#sendEnabled();
        if (enabled) {
            this.#push();
        } else {
            this.#debounce.cancel();
            this.#lastPushed = null;
        }
        this.#deps.onChanged();
    }

    /**
     * cabbie has the bus name, owned by the unique name `owner`. A new owner
     * (a started or restarted daemon) gets the preference; the owner it was
     * last sent to does not, so an emergency release (the daemon disabling
     * itself) holds across a lock until the user re-enables. Focus is pushed
     * and Status() read either way, and `onChanged` runs when the daemon was
     * absent before.
     */
    daemonAppeared(owner: string): void {
        if (this.#stopped) return;
        const appeared = !this.#daemonPresent;
        this.#daemonPresent = true;
        this.#lastPushed = null;
        const applied = this.#applied;
        if (applied === null || applied.owner !== owner || applied.enabled !== this.#enabled) {
            this.#applied = {owner, enabled: this.#enabled};
            this.#deps.bus.setEnabled(this.#enabled);
        }
        this.#push();
        this.#refreshStatus();
        if (appeared) this.#deps.onChanged();
    }

    daemonVanished(): void {
        if (this.#stopped || !this.#daemonPresent) return;
        this.#daemonPresent = false;
        this.#debounce.cancel();
        this.#lastPushed = null;
        this.#statusGeneration++;
        this.#setModel(null);
    }

    /** `notify::focus-window`, or `notify::title` of the focused window. */
    focusChanged(): void {
        if (this.#pushing) this.#debounce.trigger();
    }

    setOverview(shown: boolean): void {
        if (shown === this.#overview) return;
        this.#overview = shown;
        this.#push();
    }

    setLocked(locked: boolean): void {
        if (locked === this.#locked) return;
        this.#locked = locked;
        this.#push();
    }

    /**
     * The enable toggle was clicked: flip the preference, or, when the
     * daemon disagrees with it, send the preference again (see `toggle`).
     */
    activateToggle(): void {
        if (this.#stopped) return;
        if (this.toggle.action === 'preference') {
            this.#deps.savePreference(!this.#enabled);
            return;
        }
        // `reapply` needs a model, and the model exists only while the daemon does.
        this.#sendEnabled();
        this.#lastPushed = null;
        this.#push();
    }

    /** The daemon's `StatusChanged` signal. */
    statusChanged(): void {
        if (!this.#stopped && this.#daemonPresent) this.#refreshStatus();
    }

    setFeature(name: string, on: boolean): void {
        if (!this.#stopped && this.#daemonPresent) this.#deps.bus.setFeature(name, on);
    }

    setSetting(name: string, value: string | boolean): void {
        if (!this.#stopped && this.#daemonPresent) {
            this.#deps.bus.setSetting(name, settingVariant(value));
        }
    }

    /**
     * The extension is being disabled. GNOME disables extensions when the
     * session locks, so `locked` pushes the gnome-shell tuple on the way out.
     * Any other disable leaves cabbie with no focus source, so it pushes the
     * no-source tuple rather than leave the last app's context in force.
     */
    stop(locked: boolean): void {
        if (this.#stopped) return;
        this.#debounce.cancel();
        const last = locked ? SHELL_FOCUS : NO_SOURCE_FOCUS;
        if (this.#pushing && !sameFocus(this.#lastPushed, last)) {
            this.#deps.bus.setFocus(last);
        }
        this.#stopped = true;
        this.#statusGeneration++;
        this.#model = null;
    }

    /** Send the preference to the present daemon and record it as applied. */
    #sendEnabled(): void {
        if (this.#applied !== null) this.#applied = {...this.#applied, enabled: this.#enabled};
        this.#deps.bus.setEnabled(this.#enabled);
    }

    /** Push the current focus now, unless it is what was pushed last. */
    #push(): void {
        this.#debounce.cancel();
        if (!this.#pushing) return;
        const focus = effectiveFocus(
            this.#overview || this.#locked,
            this.#deps.readWindowFocus(),
        );
        if (sameFocus(focus, this.#lastPushed)) return;
        this.#lastPushed = focus;
        this.#deps.bus.setFocus(focus);
    }

    #refreshStatus(): void {
        const generation = ++this.#statusGeneration;
        this.#deps.bus.status().then(
            raw => {
                if (generation !== this.#statusGeneration) return;
                const model = parseStatus(raw);
                if (model === null) {
                    this.#deps.log?.('cabbie Status() reply is not a dict');
                    return;
                }
                this.#setModel(model);
            },
            (e: unknown) => {
                if (generation !== this.#statusGeneration) return;
                this.#deps.log?.(`cabbie Status() failed: ${e}`);
            },
        );
    }

    #setModel(model: MacKeysModel | null): void {
        this.#model = model;
        this.#deps.onChanged();
    }
}
