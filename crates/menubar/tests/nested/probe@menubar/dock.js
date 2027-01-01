// A right click on the dock, beside the bar: their menus are the same ones.
// And a window minimizes into its tile there.
import Clutter from 'gi://Clutter';
import Meta from 'gi://Meta';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

/** With the app that `texts` finds as the first tile, and running. */
export async function runDock(t, texts, all, sleep, until) {
    const {width, height} = Main.layoutManager.primaryMonitor;
    const dock = () => all().find(w => w.get_window_type() === Meta.WindowType.DOCK && w !== t._bar && w.get_pid() !== t._bar.get_pid());
    if (!await until(() => dock()?.get_frame_rect().width === width, 5000)) {
        t._check('the dock is there', false, all().map(w => w.get_wm_class()));
        return;
    }
    // A popup is no window of its own in get_window_actors' list of these.
    const popups = () => all().filter(w => w !== dock() && w.get_pid() === dock().get_pid());
    const y = height - 35;
    const press = async down => {
        t._ptr.notify_button(global.get_current_time() * 1000, Clutter.BUTTON_SECONDARY, down ? Clutter.ButtonState.PRESSED : Clutter.ButtonState.RELEASED);
        await sleep(60);
    };
    const right = async x => {
        await t._move(x, y);
        await sleep(300);
        await press(true);
        await press(false);
        return until(() => popups().length === 1, 700);
    };
    let x = width / 4;
    while (x < width / 2 && !await right(x))
        x += 20;
    t._check('a right click on the dock opens a menu', popups().length === 1, `at ${x}`);
    // That was on the app's tile: the icon, or half the gap beside it.
    const [aimed, tile] = texts()[0].get_icon_geometry();
    t._check('the window knows its tile', aimed && x >= tile.x - 3 && x <= tile.x + tile.width + 3 && y > tile.y && y < tile.y + tile.height,
        aimed ? [x, y, tile.x, tile.y, tile.width, tile.height] : 'no icon geometry');
    await sleep(300);
    await t._shot('dock-1-menu');
    await t._key(Clutter.KEY_Escape);
    t._check('Escape closes it', await until(() => popups().length === 0, 1500));

    // Past the separator: the applications, and the downloads.
    for (const [name, at] of [['applications', 66], ['downloads', 121]]) {
        await t._move(tile.x + tile.width / 2 + at, y);
        await sleep(400);
        await t._shot(`dock-3-${name}-label`);
        await t._click(tile.x + tile.width / 2 + at, y);
        t._check(`a click opens the ${name}`, await until(() => popups().length === 1, 3000));
        await sleep(800);
        await t._shot(`dock-3-${name}`);
        await t._key(Clutter.KEY_Escape);
        t._check('and Escape closes them', await until(() => popups().length === 0, 2500));
    }
    await t._move(width / 2, height / 3);
    await sleep(400);

    const actor = texts()[0].get_compositor_private();
    const ends = [];
    const watch = global.window_manager.connect_after('minimize', (_wm, a) => {
        if (a !== actor) return;
        for (const p of ['x', 'y', 'scale-x'])
            ends.push(a.get_transition(p)?.get_interval().peek_final_value() ?? null);
    });
    const wide = actor.width;
    texts()[0].minimize();
    await until(() => ends.length > 0, 1500);
    global.window_manager.disconnect(watch);
    t._check('minimizing goes into the tile', aimed && ends[0] === tile.x && ends[1] === tile.y && Math.abs(ends[2] * wide - tile.width) < 1, ends);
    await sleep(600);
    texts()[0].unminimize();
    texts()[0].activate(global.get_current_time());
    await sleep(600);

    // Options by its name, and into its flyout.
    await right(x);
    await t._key(Clutter.KEY_o);
    await t._key(Clutter.KEY_Right);
    await sleep(200);
    await t._shot('dock-2-flyout');
    await t._key(Clutter.KEY_Left);
    // Anywhere else.
    await t._click(width / 2, height / 3);
    t._check('a click elsewhere closes it', await until(() => popups().length === 0, 1500));

    await right(x);
    await t._key(Clutter.KEY_Up);
    await t._key(Clutter.KEY_Return);
    t._check('Quit there quits the app', await until(() => texts().length === 0, 4000));
    t._check('and the menu is gone', await until(() => popups().length === 0, 1500));
    await t._move(width / 2, height / 3);
}
