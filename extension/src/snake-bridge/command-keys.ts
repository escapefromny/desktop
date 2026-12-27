/**
 * The extension's command keybindings (R3-1, B1-8): Quit, Hide and Hide
 * Others for the focused app, the same acts as the App menu's builtins.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * `command-bindings.ts` supplies the shell side (`KeybindingShell`).
 */

import {performWindowAct, type Win, type WinEnv, type WindowAct} from './window-acts.js';

/** Each keybinding: its schema key (type `as`) and the act it runs. */
export const COMMAND_KEYS: readonly {key: string; act: WindowAct}[] = [
    {key: 'quit-app', act: {kind: 'quit-app'}},
    {key: 'hide-app', act: {kind: 'hide-app'}},
    {key: 'hide-others', act: {kind: 'hide-others'}},
];

export interface KeybindingShell {
    /** `Main.wm.addKeybinding` for the setting `name`. */
    addKeybinding(name: string, handler: () => void): void;
    removeKeybinding(name: string): void;
}

/** Runs `act` on the focused window `focused`; nothing without one. */
export function runOnFocused(act: WindowAct, focused: Win | null, env: WinEnv): void {
    if (focused) performWindowAct(act, focused, env);
}

/** Adds the keybindings on `start` and removes the ones it added on `stop`. */
export class CommandKeys {
    readonly #shell: KeybindingShell;
    readonly #run: (act: WindowAct) => void;
    readonly #log: (message: string) => void;
    #added: string[] = [];

    constructor(shell: KeybindingShell, run: (act: WindowAct) => void, log: (message: string) => void) {
        this.#shell = shell;
        this.#run = run;
        this.#log = log;
    }

    /** The names added and not yet removed. */
    get added(): readonly string[] {
        return this.#added;
    }

    /** Adds every keybinding not already added. One that fails is logged and skipped. */
    start(): void {
        for (const {key, act} of COMMAND_KEYS) {
            if (this.#added.includes(key)) continue;
            try {
                this.#shell.addKeybinding(key, () => this.#run(act));
                this.#added.push(key);
            } catch (e) {
                this.#log(`adding the ${key} keybinding failed: ${e}`);
            }
        }
    }

    /** Removes every keybinding `start` added. */
    stop(): void {
        for (const key of this.#added) {
            try {
                this.#shell.removeKeybinding(key);
            } catch (e) {
                this.#log(`removing the ${key} keybinding failed: ${e}`);
            }
        }
        this.#added = [];
    }
}
