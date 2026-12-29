/**
 * The shell side of a stack tile's right-click menu (`stack-menu.ts`):
 * what the menu is made from and carrying out what was picked; and the
 * stacks rearranged by dragging, which writes the same keys.
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import type {Rearrangement} from '../arrange.js';
import {fileManager} from '../gio-async.js';
import type {DockStacks} from './dock-stacks.js';
import {stackEnv} from './dock-stacks.js';
import {editStacks, sameStacks} from './edit.js';
import {rawStacks} from './entries.js';
import {readApplicationsStack, SHOW_APPLICATIONS_KEY, STACKS_KEY} from './keys.js';
import type {StackItem} from './placement.js';
import {
    applicationsMenuTarget, folderMenuTarget, stackCommandAction, type StackCommandAction, type StackMenuCommand,
    type StackMenuTarget, type StackWrite,
} from './stack-menu.js';

export interface StackMenuPort {
    target(item: StackItem): StackMenuTarget | null;
    run(cmd: StackMenuCommand, item: StackItem): void;
    /** Carries out a drag of a stack; false when it changes nothing. */
    rearrange(to: Exclude<Rearrangement, {kind: 'favorites'}>): boolean;
}

function write(settings: Gio.Settings, w: StackWrite): void {
    switch (w.kind) {
    case 'stacks':
        // The two @girs GLib copies disagree on the Variant type; it is the same class at runtime.
        settings.set_value(STACKS_KEY, new GLib.Variant('aa{ss}', w.value) as never);
        break;
    case 'string':
        settings.set_string(w.key, w.value);
        break;
    case 'boolean':
        settings.set_boolean(w.key, w.value);
        break;
    }
}

function perform(settings: Gio.Settings, action: StackCommandAction, log: (message: string) => void): void {
    switch (action.kind) {
    case 'write':
        write(settings, action.write);
        break;
    case 'show-items': {
        const folder = Gio.File.new_for_path(action.path);
        fileManager('ShowItems', folder.get_uri(), folder.get_parent()?.get_uri() ?? folder.get_uri(), log);
        break;
    }
    case 'show-folders': {
        const uri = Gio.File.new_for_path(action.path).get_uri();
        fileManager('ShowFolders', uri, uri, log);
        break;
    }
    case 'none':
        break;
    }
}

export function stackMenuPort(settings: Gio.Settings, stacks: DockStacks, log: (message: string) => void): StackMenuPort {
    return {
        target(item) {
            if (item.stack === 'applications') return applicationsMenuTarget(readApplicationsStack(settings));
            const snapshot = stacks.stack(item.key);
            return snapshot?.kind === 'folder' ? folderMenuTarget(snapshot) : null;
        },
        run(cmd, item) {
            const action = stackCommandAction(cmd, item, {
                stacks: settings.get_value(STACKS_KEY).recursiveUnpack(),
                env: stackEnv(),
                applications: readApplicationsStack(settings),
            });
            perform(settings, action, log);
        },
        rearrange(to) {
            if (to.kind === 'applications-off') return settings.set_boolean(SHOW_APPLICATIONS_KEY, false);
            const stored = settings.get_value(STACKS_KEY).recursiveUnpack();
            const value = editStacks(stored, to.edit, stackEnv());
            if (sameStacks(rawStacks(stored), value)) return false;
            write(settings, {kind: 'stacks', value});
            return true;
        },
    };
}
