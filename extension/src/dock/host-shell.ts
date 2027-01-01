/**
 * The dock program's host: runs `efny-dock` (`PROGRAM_PATH`) through the
 * shared supervisor (`../program/supervisor.js`), tells it what to show
 * (`content-shell.ts`) and where (`window-shell.ts`), carries out what it
 * is asked (`actions-shell.ts`, after `checks.ts`), blurs the wallpaper behind it (`backdrop-shell.ts`), and makes the dock
 * work in the overview (`overview-host.ts`, `drag-shell.ts`) and windows
 * minimize into it (`minimize-shell.ts`). Every run gets the whole state when it matches the handshake and starts with
 * nothing open.
 *
 * `onGaveUp` hears, at most once, that the program is missing, does not
 * speak this protocol, or keeps dying. It must not stop this host
 * synchronously from inside that call.
 *
 * `stop()` in any state kills the program first, so nothing it sends
 * arrives after, then tears down the rest in reverse.
 */

import type Gio from 'gi://Gio';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {LogOnce} from '../program/log-once.js';
import {programSpawner} from '../program/process-shell.js';
import {Supervisor} from '../program/supervisor.js';
import {mainLoopTimers} from '../program/timers.js';
import {DockActions} from './actions-shell.js';
import {DockBackdrop} from './backdrop-shell.js';
import {Sent} from './checks.js';
import {DockContent} from './content-shell.js';
import {DockDrag} from './drag-shell.js';
import {DockMinimize} from './minimize-shell.js';
import {DockInOverview} from './overview-host.js';
import {PROGRAM_PATH} from './program.js';
import type {HostMessage} from './protocol-host.js';
import type {ProgramMessage} from './protocol-program.js';
import {reachOf} from './reach.js';
import {Session} from './session.js';
import {ICON_SIZE_KEY} from './settings.js';
import {DockPlacement} from './window-shell.js';

export const LOG_PREFIX = '[escapefromny] dock process:';

export interface ProcessDock {
    stop(): void;
}

/** Starts the host and the program. Throws only if the host itself cannot be built (nothing is left then). */
export function startProcessDock(settings: Gio.Settings, onGaveUp: (reason: string) => void,
    log: (message: string) => void): ProcessDock {
    const logs = new LogOnce(log, LOG_PREFIX);
    const made: (() => void)[] = [];
    const undo = () => {
        for (const step of made.reverse()) {
            try {
                step();
            } catch (e) {
                logs.once('failed:stop', () => `a teardown step failed: ${e}`);
            }
        }
        made.length = 0;
    };
    try {
        const timers = mainLoopTimers(logs);
        made.push(() => timers.clear());
        const sent = new Sent();
        let supervisor: Supervisor<HostMessage, ProgramMessage> | null = null;
        const send = (m: HostMessage) => {
            if (supervisor?.send(m)) sent.sent(m);
        };

        let actions: DockActions | null = null;
        let minimize: DockMinimize | null = null;
        const content = new DockContent(settings, m => {
            send(m);
            if (m.type === 'tiles') minimize?.sync();
        }, app => actions?.launched(app), logs);
        made.push(() => content.destroy());
        const a = new DockActions(settings, content, send, logs);
        actions = a;
        made.push(() => a.destroy());

        let overview: DockInOverview | null = null;
        let backdrop: DockBackdrop | null = null;
        const placement = new DockPlacement({
            screen: screen => send({type: 'screen', ...screen}),
            window: win => overview?.window(win),
            placed: () => {
                minimize?.sync();
                backdrop?.update();
            },
        }, logs, content.config().iconSize);
        made.push(() => placement.destroy());
        const behind = new DockBackdrop(() => placement.window?.get_frame_rect() ?? null, logs);
        backdrop = behind;
        made.push(() => behind.destroy());
        const sizeChanged = settings.connect(`changed::${ICON_SIZE_KEY}`,
            logs.guard('failed:icon-size', 'following dock-icon-size', () => {
                placement.setIconSize(content.config().iconSize);
                minimize?.sync();
            }));
        made.push(() => settings.disconnect(sizeChanged));
        const reach = (magnified: boolean) => {
            const cfg = content.config();
            return reachOf(placement.window?.get_frame_rect() ?? null, content.tiles, magnified,
                cfg.magnification, cfg.iconSize);
        };
        const o = new DockInOverview({
            get window() {
                return placement.window;
            },
            get popupOpen() {
                return placement.popupOpen;
            },
            owns: win => placement.owns(win),
            reach,
        }, logs);
        overview = o;
        made.push(() => o.destroy());
        const drag = new DockDrag({
            layer: o.layer, strip: placement.strut, reach: () => reach(o.out), tiles: () => content.tiles,
            iconSize: () => content.config().iconSize,
            gap: place => send({type: 'gap', place}),
        }, logs);
        made.push(() => drag.destroy());
        const min = new DockMinimize({
            reach: () => reach(false), tiles: () => content.tiles, iconSize: () => content.config().iconSize,
        }, logs);
        minimize = min;
        made.push(() => min.destroy());
        const showing = Main.overview.connect('showing',
            logs.guard('overview:showing', 'closing for the overview', () => send({type: 'close'})));
        made.push(() => Main.overview.disconnect(showing));

        const forget = () => {
            sent.reset();
            a.forget();
            drag.forget();
        };
        const s = new Supervisor<HostMessage, ProgramMessage>(
            (wire, t, ev, l) => new Session(wire, t, ev, l),
            programSpawner([PROGRAM_PATH], logs, run => placement.setRun(run)),
            timers,
            {
                ready: () => {
                    forget();
                    const screen = placement.screen();
                    const [config, ...rest] = content.whole();
                    for (const m of [config, ...(screen ? [{type: 'screen', ...screen} as const] : []), ...rest]) send(m);
                },
                message: (m: ProgramMessage) => {
                    if (m.type === 'shape') {
                        behind.shape(m);
                        return;
                    }
                    const why = sent.check(m);
                    if (why === null) a.run(m);
                    else logs.once(`ignored:${m.type}`, () => `ignored a ${m.type}: ${why}`);
                },
                gone: () => {
                    forget();
                    behind.shape(null);
                    placement.setRun(null);
                },
                gaveUp: onGaveUp,
            },
            logs,
        );
        supervisor = s;
        // First in the teardown: the program goes before anything it could still talk to.
        made.push(() => s.stop());
        s.start();
    } catch (e) {
        undo();
        throw e;
    }
    let stopped = false;
    return {
        stop: () => {
            if (stopped) return;
            stopped = true;
            undo();
        },
    };
}
