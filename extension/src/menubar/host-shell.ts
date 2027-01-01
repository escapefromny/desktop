/**
 * The menu bar's host: runs `efny-menubar`, puts its window where the
 * panel is and the panel out of sight, blurs the wallpaper behind it, tells it of the screen and the
 * focused window, and does what only the shell can (quit, minimize, press
 * a key). It asks snake for the menus itself.
 *
 * The panel is not taken apart: it is made invisible and unclickable, and
 * is back the moment the bar is not there. What the shell opens from it by
 * a key, such as the notifications, still works.
 *
 * `onGaveUp` hears, at most once, that the program is missing, does not
 * fit, or keeps dying. It must not stop the host from inside that call.
 */

import type Clutter from 'gi://Clutter';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {LogOnce} from '../program/log-once.js';
import {ProgramInOverview} from '../program/overview-shell.js';
import {programSpawner} from '../program/process-shell.js';
import {Supervisor} from '../program/supervisor.js';
import {mainLoopTimers} from '../program/timers.js';
import {sendAccelerator} from '../snake-bridge/accel.js';
import {refocus} from '../snake-bridge/index.js';
import {shellWinEnv} from '../snake-bridge/window-actions.js';
import type {Win} from '../snake-bridge/window-acts.js';
import {BarActions} from './actions.js';
import {Backdrop} from './backdrop-shell.js';
import {Cover} from './cover.js';
import {FocusedFacts} from './facts-shell.js';
import {PROGRAM_PATH} from './program.js';
import {MENUBAR_PROTOCOL, type FromBar, type ToBar} from './protocol.js';
import {BarPlacement} from './window-shell.js';

const wmClass = (win: Win) => (win as unknown as {wm_class: string | null}).wm_class;

function hidePanel(hidden: boolean): void {
    const panel = Main.layoutManager.panelBox as unknown as Clutter.Actor;
    panel.opacity = hidden ? 0 : 255;
    Shell.util_set_hidden_from_pick(panel as never, hidden);
}

/** Starts the bar; the result stops it. Throws only if nothing was left behind. */
export function startMenubar(onGaveUp: (reason: string) => void): () => void {
    const log = new LogOnce(text => console.log(text), '[escapefromny] menu bar:');
    const undo: (() => void)[] = [];
    const stop = () => {
        for (const step of undo.splice(0).reverse()) {
            try {
                step();
            } catch (e) {
                log.once('failed:stop', () => `a teardown step failed: ${e}`);
            }
        }
    };
    try {
        const timers = mainLoopTimers(log);
        undo.push(() => timers.clear());
        const cover = new Cover(timers, hidePanel);
        undo.push(() => cover.stop());

        let supervisor: Supervisor<ToBar, FromBar> | null = null;
        let overview: ProgramInOverview | null = null;
        const backdrop = new Backdrop(color => supervisor?.send({type: 'backdrop', ...color}), timers, log);
        undo.push(() => backdrop.destroy());
        const placement = new BarPlacement({
            screen: (width, height) => supervisor?.send({type: 'screen', width, height}),
            shown: there => {
                cover.bar(there);
                backdrop.show(there);
                // It listens by now, and hears of the app in front.
                if (there) refocus();
            },
            window: win => overview?.window(win),
        }, log);
        undo.push(() => placement.destroy());
        const facts = new FocusedFacts((id, f) => supervisor?.send({type: 'window', id, facts: f}), win => placement.owns(win), log);
        undo.push(() => facts.destroy());
        const actions = new BarActions({
            timers,
            menuOpen: () => placement.menuOpen,
            window: id => shellWinEnv.allWindows().find(w => w.get_id() === id) ?? null,
            siblings: win => {
                const name = wmClass(win);
                return name ? shellWinEnv.allWindows().filter(w => wmClass(w) === name) : [win];
            },
            focused: () => global.display.focus_window?.get_id() ?? 0,
            env: shellWinEnv,
            press: keys => sendAccelerator(keys),
            log: (kind, text) => log.once(kind, text),
        });
        undo.push(() => actions.stop());

        const o = new ProgramInOverview('efny-menubar', placement, log);
        overview = o;
        undo.push(() => o.destroy());
        const say = () => supervisor?.send({type: 'overview', shown: overviewShown});
        const follow = (signal: string, shown: boolean) => {
            const id = Main.overview.connect(signal, log.guard(`overview:tell:${signal}`, 'following the overview', () => {
                overviewShown = shown;
                say();
            }));
            undo.push(() => Main.overview.disconnect(id));
        };
        let overviewShown = Main.overview.visible;
        follow('showing', true);
        // As it starts to go: the menus are back with the windows.
        follow('hiding', false);

        const s = new Supervisor<ToBar, FromBar>(MENUBAR_PROTOCOL,
            programSpawner([PROGRAM_PATH, '--hosted'], log, run => placement.setRun(run)), timers, {
                ready: () => {
                    const screen = placement.screen();
                    if (screen) supervisor?.send({type: 'screen', ...screen});
                    if (backdrop.color) supervisor?.send({type: 'backdrop', ...backdrop.color});
                    facts.again();
                    say();
                },
                message: m => {
                    if (m.type === 'leave-overview') Main.overview.hide();
                    else actions.run(m);
                },
                gone: () => {
                    actions.stop();
                    placement.setRun(null);
                },
                gaveUp: reason => {
                    log.line(`gave up: ${reason}`);
                    onGaveUp(reason);
                },
            }, log);
        supervisor = s;
        // The first to go: the program, before anything it could still ask.
        undo.push(() => s.stop());
        s.start();
    } catch (e) {
        stop();
        throw e;
    }
    return stop;
}
