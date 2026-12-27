/**
 * The "Mac keys" tile's lifecycle: build it, keep it in step with cabbie,
 * route its clicks and the toggle keybinding, and take it all down again.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * `quick-settings.ts` supplies the shell side (`TileShell`).
 */

import {TOGGLE_SHORTCUT_KEY} from './shortcut.js';
import {menuEntries, tileView, type MenuAction, type MenuEntry, type TileState, type TileView} from './tile.js';

/** cabbie as the tile sees it (`index.ts`). */
export interface MacKeysSource {
    /** Null while cabbie is not enabled. */
    tileState(): TileState | null;
    /** Call `listener` whenever `tileState()` may have changed; returns the unsubscribe. */
    subscribe(listener: () => void): () => void;
    activateToggle(): void;
    setFeature(name: string, on: boolean): void;
    setSetting(name: string, value: string): void;
}

export interface TileHandlers {
    /** The tile itself was clicked. */
    click(): void;
    /** A menu item was activated. */
    choose(action: MenuAction): void;
}

/** A tile that has been added to Quick Settings. */
export interface TileWidget {
    render(view: TileView, entries: MenuEntry[]): void;
    /** Removes the tile and its indicator from Quick Settings. */
    destroy(): void;
}

export interface TileShell {
    addTile(handlers: TileHandlers): TileWidget;
    /** `Main.wm.addKeybinding` for the setting `name`. */
    addKeybinding(name: string, handler: () => void): void;
    removeKeybinding(name: string): void;
}

/** The tile's state while cabbie is not enabled: absent daemon, preference off. */
const NO_CABBIE: TileState = {preference: false, daemonPresent: false, model: null};

export class MacKeysTile {
    readonly #source: MacKeysSource;
    readonly #shell: TileShell;
    #widget: TileWidget | null = null;
    #unsubscribe: (() => void) | null = null;
    #keybinding = false;

    constructor(source: MacKeysSource, shell: TileShell) {
        this.#source = source;
        this.#shell = shell;
    }

    get started(): boolean {
        return this.#widget !== null;
    }

    start(): void {
        if (this.#widget !== null) return;
        this.#widget = this.#shell.addTile({
            click: () => this.toggle(),
            choose: action => this.#choose(action),
        });
        this.#unsubscribe = this.#source.subscribe(() => this.#render());
        this.#shell.addKeybinding(TOGGLE_SHORTCUT_KEY, () => this.toggle());
        this.#keybinding = true;
        this.#render();
    }

    stop(): void {
        if (this.#keybinding) {
            this.#shell.removeKeybinding(TOGGLE_SHORTCUT_KEY);
            this.#keybinding = false;
        }
        this.#unsubscribe?.();
        this.#unsubscribe = null;
        this.#widget?.destroy();
        this.#widget = null;
    }

    /** A tile click or the toggle keybinding. */
    toggle(): void {
        if (this.#widget !== null) this.#source.activateToggle();
    }

    #choose(action: MenuAction): void {
        if (this.#widget === null) return;
        if (action.kind === 'feature') this.#source.setFeature(action.name, action.on);
        else this.#source.setSetting(action.name, action.value);
    }

    #render(): void {
        if (this.#widget === null) return;
        const state = this.#source.tileState() ?? NO_CABBIE;
        const view = tileView(state);
        this.#widget.render(view, view.menuEnabled ? menuEntries(state.model) : []);
    }
}
