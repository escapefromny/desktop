// A right click on the dock, beside the bar: their menus are the same ones.
// And a window minimizes into its tile there.
import Clutter from 'gi://Clutter';
import GdkPixbuf from 'gi://GdkPixbuf';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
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

    await behind(t, tile, height, sleep);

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

/** On a striped wallpaper: all of what is behind the dock is blurred, and nothing beside it is. */
async function behind(t, tile, height, sleep) {
    const STRIPE = 8, {width} = Main.layoutManager.primaryMonitor;
    const bytes = new Uint8Array(width * height * 3);
    for (let i = 0; i < bytes.length; i++)
        bytes[i] = Math.floor(Math.floor(i / 3) % width / STRIPE) % 2 * 255;
    const file = `${GLib.getenv('PROBE_OUT')}/stripes.png`;
    GdkPixbuf.Pixbuf.new_from_bytes(new GLib.Bytes(bytes), GdkPixbuf.Colorspace.RGB, false, 8, width, height, width * 3)
        .savev(file, 'png', [], []);
    const wallpaper = new Gio.Settings({schema_id: 'org.gnome.desktop.background'});
    wallpaper.set_string('picture-uri', `file://${file}`);
    wallpaper.set_string('picture-uri-dark', `file://${file}`);
    const pixel = (x, y) => new Promise(res => new Shell.Screenshot().pick_color(x, y, (o, r) => {
        const [, c] = o.pick_color_finish(r);
        res((c.red + c.green + c.blue) / 3);
    }));
    const striped = async (x, y) => Math.abs(await pixel(x, y) - Math.floor(x / STRIPE) % 2 * 255) < 3;
    // The dock's middle, and its left edge there: the first that is no stripe.
    const y = height - 4 - 30;
    const edge = async () => {
        for (let x = Math.round(tile.x) - 80; x < tile.x; x++) {
            if (!await striped(x, y))
                return x;
        }
        return null;
    };
    const check = async name => {
        const x = await edge();
        const inside = [];
        for (let i = 1; x !== null && i <= 4; i++)
            inside.push(Math.round(await pixel(x + i, y)));
        t._check(`${name} the dock is over a blur from its very edge`, inside.length === 4 && Math.max(...inside) - Math.min(...inside) <= 12, {x, inside});
        // A rounded corner has the wallpaper as it is.
        const corner = x !== null && await striped(x + 1, height - 4 - 60 + 1) && await striped(x + 2, height - 4 - 60 + 1);
        t._check(`${name} its corners are round`, corner);
        return x;
    };
    // Clear of the dock, as windows are not blurred.
    for (const w of global.get_window_actors().map(a => a.meta_window)) {
        if (/TextEditor/i.test(w.get_wm_class() ?? ''))
            w.move_frame(true, w.get_frame_rect().x, 40);
    }
    await t._move(width / 2, height / 3);
    await sleep(2500);
    const rest = await check('at rest');
    await t._shot('dock-4-stripes');
    await t._move(tile.x + tile.width / 2, height - 30);
    await sleep(900);
    const grown = await check('with its icons grown');
    t._check('which is wider', rest !== null && grown !== null && grown < rest, [rest, grown]);
    await t._shot('dock-4-stripes-grown');
    await t._move(width / 2, height / 3);
    for (const key of ['picture-uri', 'picture-uri-dark'])
        wallpaper.reset(key);
    await sleep(800);
}
