// The bar in the panel's place, run by the real extension.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {runDock} from './dock.js';
import {runLook} from './look.js';

const SKULL = 26, APP = 100, WINDOW = 337, MIDDLE = 16;

export async function runHosted(t, bars, all, sleep, until) {
    const panel = Main.layoutManager.panelBox;
    const covered = () => panel.opacity === 0;
    const rect = w => (r => [r.x, r.y, r.width, r.height])(w.get_frame_rect());
    const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
    const {width, height} = Main.layoutManager.primaryMonitor;
    const settings = Main.extensionManager.lookup('snake@escapefromny').stateObj.getSettings();
    const adopt = async () => {
        await until(() => covered() && bars()[0]?.get_frame_rect().width === width, 10000);
        t._bar = bars()[0];
        await sleep(300);
    };
    const texts = () => all().filter(w => /TextEditor/i.test(w.get_wm_class() ?? ''));
    const edit = async () => {
        t._spawn(['gnome-text-editor', '--standalone'], 'app');
        await until(() => texts().length > 0, 10000);
        await sleep(500);
        texts()[0].activate(global.get_current_time());
        await sleep(2000);
    };
    const kill = () => t._bar.get_pid();

    await adopt();
    t._check('the bar is where the panel was', same(rect(t._bar), [0, 0, width, 32]), rect(t._bar));
    t._check('it is a dock on every workspace', t._bar.get_window_type() === Meta.WindowType.DOCK && t._bar.is_on_all_workspaces());
    t._check('and is not on the window list', t._bar.is_skip_taskbar());
    t._check('the panel is out of sight', covered());
    await runLook(t, settings, sleep, until);
    await edit();
    const [app] = texts();
    app.maximize();
    await sleep(600);
    t._check('a maximized window stays below it', same(rect(app).slice(0, 3), [0, 32, width]), rect(app));
    await t._shot('hosted-1-maximized');

    await t._click(APP, MIDDLE);
    t._check('a click opens a menu', t._popups().length === 1);
    await sleep(300);
    await t._shot('hosted-2-menu');
    await t._key(Clutter.KEY_Escape);
    await sleep(500);
    t._check('the app has the focus again after', global.display.focus_window === app, global.display.focus_window?.get_wm_class() ?? 'none');

    // Opens the menu at `x`, goes `steps` down, or up, and chooses.
    const choose = async (x, steps, shot) => {
        await t._click(x, MIDDLE);
        await sleep(300);
        for (let i = 0; i < Math.abs(steps); i++)
            await t._key(steps < 0 ? Clutter.KEY_Up : Clutter.KEY_Down);
        await t._shot(shot);
        await t._key(Clutter.KEY_Return);
        await sleep(900);
    };
    const alive = () => texts().includes(app);
    await choose(WINDOW, 1, 'hosted-minimize');
    t._check('Minimize minimizes', alive() && app.minimized);
    app.unminimize();
    app.activate(global.get_current_time());
    await sleep(1500);
    await choose(WINDOW, 2, 'hosted-restore');
    t._check('Restore restores', alive() && !app.is_maximized());
    await choose(WINDOW, 2, 'hosted-maximize');
    t._check('and is Maximize then', alive() && app.is_maximized());
    if (!alive())
        return;

    app.make_fullscreen();
    await sleep(700);
    await t._shot('hosted-3-fullscreen');
    t._check('a fullscreen window covers it all', same(rect(app), [0, 0, width, height]), rect(app));
    app.unmake_fullscreen();
    await sleep(700);
    t._check('and the panel stays away after', covered() && panel.visible);

    // The overview: the bar is there, without the app's menus, and works.
    const open = async () => {
        Main.overview.show();
        await until(() => Main.overview.visible && !Main.overview.animationInProgress);
        await sleep(500);
    };
    const [cx, cy] = [width / 2, height - 200];
    const search = () => Main.overview.searchEntry.get_text();
    await t._move(cx, cy);
    await open();
    t._check('the overview has the bar, not the panel', covered() && t._bar.get_compositor_private().get_parent() !== global.window_group);
    await t._shot('hosted-4-overview');
    await t._click(APP, MIDDLE);
    t._check('without the app\'s menus', t._popups().length === 0 && Main.overview.visible);
    await t._click(SKULL, MIDDLE);
    t._check('the skull\'s menu opens there', t._popups().length === 1);
    await t._key(Clutter.KEY_Down);
    await t._key(Clutter.KEY_Down);
    await t._shot('hosted-4-overview-menu');
    t._check('the keys are the menu\'s', search() === '');
    await t._key(Clutter.KEY_Escape);
    await sleep(400);
    t._check('Escape closes it, and not the overview', t._popups().length === 0 && Main.overview.visible && !Main.overview.animationInProgress);
    await t._click(SKULL, MIDDLE);
    await t._click(40, height / 2);
    await sleep(400);
    t._check('a click elsewhere closes it', t._popups().length === 0);
    if (!Main.overview.visible)
        await open();
    await t._move(SKULL, MIDDLE);
    await t._key(Clutter.KEY_t);
    await sleep(400);
    t._check('typing searches, on the bar', search() === 't', search());
    await t._move(cx, cy);
    await t._key(Clutter.KEY_e);
    await sleep(400);
    t._check('and off it', search() === 'te', search());
    await t._key(Clutter.KEY_Escape);
    await sleep(600);
    if (!Main.overview.visible)
        await open();
    if (GLib.getenv('PROBE_DOCK')) {
        const dock = () => all().find(w => w.get_window_type() === Meta.WindowType.DOCK && w !== t._bar);
        await until(dock, 5000);
        const r = dock().get_frame_rect();
        const at = [r.x + r.width / 2, r.y + r.height - 30];
        for (let i = 1; i <= 2; i++) {
            await t._move(...at);
            await sleep(400);
            await t._shot(`hosted-4-dock-${i}`);
            t._check(`the pointer is the dock's (${i})`, global.stage.get_grab_actor() === null);
            // Straight across, as a pointer that is moved fast.
            await t._click(SKULL, MIDDLE);
            t._check(`and then the bar's (${i})`, t._popups().length === 1);
            await t._key(Clutter.KEY_Escape);
            await sleep(400);
        }
        await t._move(cx, cy);
        await sleep(200);
        t._check('and the overview\'s again', global.stage.get_grab_actor() !== null);
    }
    // Something chosen there starts, so the overview goes.
    await t._click(SKULL, MIDDLE);
    await t._key(Clutter.KEY_Down);
    await t._key(Clutter.KEY_Return);
    t._check('choosing an item leaves the overview', await until(() => !Main.overview.visible, 3000));
    if (Main.overview.visible)
        Main.overview.hide();
    await until(() => !Main.overview.visible);
    await sleep(500);
    t._check('nothing is left of its grabs', global.stage.get_grab_actor() === null && Main.modalCount === 0, `${Main.modalCount}`);
    t._check('and the bar is back among the windows', covered() && t._bar.get_compositor_private().get_parent() === global.window_group
        || t._bar.get_compositor_private().get_parent() === global.top_window_group);
    // It was Settings: gone again, so that nothing is behind the app.
    const settled = () => all().filter(w => /Settings|control-center/i.test(w.get_wm_class() ?? ''));
    await until(() => settled().length > 0, 6000);
    settled().forEach(w => w.delete(global.get_current_time()));
    await until(() => settled().length === 0);
    app.activate(global.get_current_time());
    await sleep(1200);

    // Quit, the last item of the app's menu.
    await choose(APP, -1, 'hosted-quit');
    t._check('Quit quits the app', await until(() => texts().length === 0, 3000));
    await sleep(1000);
    await t._shot('hosted-nobody');
    await t._click(APP, MIDDLE);
    t._check('and its menus go with it', t._popups().length === 0);
    await edit();
    t._check('and another can be shown', texts().length === 1);
    if (GLib.getenv('PROBE_FULL')) {
        await runDock(t, settings, texts, all, sleep, until);
        await edit();
    }

    // Killed: it comes back, and the panel is not seen meanwhile.
    let flashed = false;
    const id = panel.connect('notify::opacity', () => (flashed ||= !covered()));
    let pid = kill();
    GLib.spawn_command_line_sync(`kill -9 ${pid}`);
    t._check('killed, it is started again', await until(() => bars()[0] && bars()[0].get_pid() !== pid && bars()[0].get_frame_rect().width === width, 8000));
    await adopt();
    t._check('without the panel showing', !flashed);
    panel.disconnect(id);
    await sleep(1500);
    await t._click(APP, MIDDLE);
    t._check('and its menus open', t._popups().length === 1);
    await sleep(300);
    await t._shot('hosted-5-again');
    await t._key(Clutter.KEY_Escape);
    await sleep(400);

    settings.set_boolean('menubar-enabled', false);
    t._check('off: the panel is back', await until(() => !covered() && bars().length === 0, 3000));
    await sleep(300);
    await t._shot('hosted-6-off');
    settings.set_boolean('menubar-enabled', true);
    await adopt();
    t._check('on: so is the bar', covered() && bars().length === 1);

    // Killed again and again: the panel takes over.
    for (let i = 0; i < 5; i++) {
        await until(() => bars().length === 1, 6000);
        pid = bars()[0]?.get_pid();
        if (pid)
            GLib.spawn_command_line_sync(`kill -9 ${pid}`);
        await until(() => bars().length === 0, 2000);
    }
    t._check('a bar that keeps dying is given up on', await until(() => !covered(), 4000));
    await sleep(3000);
    t._check('and stays away', bars().length === 0 && !covered());
    settings.set_boolean('menubar-enabled', false);
    await sleep(100);
    settings.set_boolean('menubar-enabled', true);
    await adopt();
    t._check('until it is turned off and on', covered() && bars().length === 1);
}
