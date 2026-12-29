// A right click on the dock, beside the bar: their menus are the same ones.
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
    await sleep(300);
    await t._shot('dock-1-menu');
    await t._key(Clutter.KEY_Escape);
    t._check('Escape closes it', await until(() => popups().length === 0, 1500));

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
