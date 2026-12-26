// Drives efny-menubar's plain window inside the nested shell, next to the
// real extension and snake, and writes $PROBE_OUT/results.json.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {runDemo} from './demo.js';
import {runHosted} from './hosted.js';

const OUT = GLib.getenv('PROBE_OUT');
const BAR = 'com.escapefromny.menubar';
// Where the bar's window goes, and the first titles in it.
const X = 60, Y = 60, SKULL = X + 26, APP = X + 100;

const sleep = ms => new Promise(r => GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
    r();
    return GLib.SOURCE_REMOVE;
}));

async function until(fn, ms = 5000) {
    for (let t = 0; t < ms; t += 50) {
        if (fn())
            return true;
        await sleep(50);
    }
    return false;
}

const all = () => global.get_window_actors().map(a => a.meta_window);
const now = () => GLib.get_monotonic_time();

export default class Probe extends Extension {
    enable() {
        this.results = [];
        this._run().catch(e => this._check('RUNNER', false, `${e}\n${e.stack}`)).finally(() => this._write(true));
    }

    disable() {}

    _write(done) {
        GLib.file_set_contents(`${OUT}/results.json`, JSON.stringify({done, results: this.results}, null, 1));
    }

    _check(name, ok, detail = '') {
        this.results.push({name, ok, detail: typeof detail === 'string' ? detail : JSON.stringify(detail)});
        this._write(false);
    }

    async _shot(name) {
        const stream = Gio.File.new_for_path(`${OUT}/${name}.png`).replace(null, false, Gio.FileCreateFlags.NONE, null);
        await new Promise(res => new Shell.Screenshot().screenshot(true, stream, (o, r) => {
            o.screenshot_finish(r);
            res();
        }));
        stream.close(null);
    }

    async _move(x, y) {
        this._ptr.notify_absolute_motion(now(), x, y);
        await sleep(60);
    }

    async _press(down) {
        this._ptr.notify_button(now(), Clutter.BUTTON_PRIMARY, down ? Clutter.ButtonState.PRESSED : Clutter.ButtonState.RELEASED);
        await sleep(60);
    }

    async _click(x, y) {
        await this._move(x, y);
        await this._press(true);
        await this._press(false);
        await sleep(400);
    }

    async _key(sym) {
        this._kbd.notify_keyval(now(), sym, Clutter.KeyState.PRESSED);
        this._kbd.notify_keyval(now(), sym, Clutter.KeyState.RELEASED);
        await sleep(250);
    }

    /** What snake printed, from line `from`. */
    _snake(from = 0) {
        const [, b] = GLib.file_get_contents(`${OUT}/snake.log`);
        return new TextDecoder().decode(b).split('\n').slice(from);
    }

    _opened(from) {
        return this._snake(from).flatMap(l => /^\[submenu\] Opening: (.*)/.exec(l)?.[1] ?? []);
    }

    _spawn(argv, log) {
        const l = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
        l.set_stderr_file_path(`${OUT}/${log}.log`);
        return l.spawnv(argv);
    }

    /** The bar's process has one window besides the bar itself: the popup. */
    _popups() {
        return all().filter(w => w !== this._bar && w.get_pid() === this._bar.get_pid());
    }

    async _run() {
        const seat = global.stage.context.get_backend().get_default_seat();
        this._ptr = seat.create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
        this._kbd = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
        await until(() => !Main.layoutManager._startingUp, 10000);
        await sleep(1000);
        Main.overview.hide();
        await until(() => !Main.overview.visible);
        await sleep(400);

        if (GLib.getenv('PROBE_HOSTED')) {
            await runHosted(this, () => all().filter(w => w.get_wm_class() === BAR), all, sleep, until);
            return;
        }
        if (GLib.getenv('PROBE_SOAK')) {
            await runDemo(this, GLib.getenv('PROBE_BIN'), {x: X, y: Y, app: X + 70}, () => all().filter(w => w.get_wm_class() === BAR), sleep, until);
            return;
        }
        const proc = this._spawn([GLib.getenv('PROBE_BIN')], 'menubar');
        let ended = false;
        proc.wait_async(null, () => (ended = true));
        const bar = () => all().find(w => w.get_wm_class() === BAR);
        await until(() => bar()?.get_frame_rect().width > 1, 10000);
        this._bar = bar();
        await sleep(500);
        this._bar.move_frame(false, X, Y);
        this._bar.make_above();
        this._spawn(['gnome-text-editor', '--standalone'], 'app');
        const app = () => all().find(w => /TextEditor/i.test(w.get_wm_class() ?? ''));
        await until(app, 10000);
        await sleep(500);
        app().move_frame(false, 200, 240);
        app().activate(global.get_current_time());
        await sleep(2500);
        const focus = () => global.display.focus_window?.get_wm_class() ?? 'none';
        this._check('the app has the focus', /TextEditor/i.test(focus()), focus());
        await this._shot('1-bar');

        let mark = this._snake().length;
        await this._click(APP, Y + 16);
        this._check('a click opens the popup', this._popups().length === 1, focus());
        await sleep(400);
        this._check('snake served the app menu', this._opened(mark).includes('k:app'), this._opened(mark));
        await this._shot('2-app-menu');

        const [popup] = this._popups();
        mark = this._snake().length;
        for (let x = APP; x < X + 700; x += 12)
            await this._move(x, Y + 16);
        await sleep(400);
        const scrubbed = [...new Set(this._opened(mark))];
        this._check('scrubbing opens every menu', scrubbed.length >= 4, scrubbed);
        this._check('in the same popup', !!popup && this._popups()[0] === popup);
        await this._shot('3-scrubbed');

        await this._key(Clutter.KEY_Left);
        await sleep(300);
        await this._key(Clutter.KEY_Down);
        await this._shot('4-keyboard');
        await this._key(Clutter.KEY_Escape);
        await sleep(200);
        this._check('escape closes it', this._popups().length === 0);

        // Press on the skull, drag to an item, and off again.
        await this._move(SKULL, Y + 16);
        await this._press(true);
        await sleep(400);
        for (let i = 1; i <= 8; i++)
            await this._move(SKULL + i * 4, Y + 16 + i * 9);
        await this._shot('5-dragged');
        this._check('the menu stays up during a drag', this._popups().length === 1);
        await this._move(SKULL + 600, Y + 500);
        await this._press(false);
        await sleep(300);
        this._check('letting go over nothing closes it', this._popups().length === 0);

        await this._click(APP, Y + 16);
        this._check('it opens again', this._popups().length === 1);
        await this._click(1200, 750);
        this._check('a click elsewhere closes it', this._popups().length === 0);

        // A real app's tray icon. No battery here, so only the clock and this
        // computer's own Bluetooth are after it.
        this._spawn(['python3', GLib.getenv('PROBE_INDICATOR')], 'indicator');
        const said = () => new TextDecoder().decode(GLib.file_get_contents(`${OUT}/indicator.log`)[1]);
        await until(() => /ready/.test(said()));
        await sleep(1000);
        await this._click(APP, Y + 16);
        for (let i = 0; i < 3 + (GLib.file_test('/sys/class/bluetooth/hci0', GLib.FileTest.EXISTS) ? 1 : 0); i++)
            await this._key(Clutter.KEY_Left);
        await sleep(300);
        await this._shot('6-tray');
        await this._key(Clutter.KEY_Return);
        this._check('a real tray menu item runs in its app', await until(() => /chose _First/.test(said()), 3000), said());
        await sleep(300);

        // Quickly, many times: a grab refused or a popup left behind shows here.
        for (let i = 0; i < 20; i++) {
            await this._move(i % 2 ? SKULL : APP, Y + 16);
            await this._press(true);
            await this._press(false);
        }
        await sleep(500);
        const left = this._popups().length;
        await this._key(Clutter.KEY_Escape);
        await sleep(300);
        this._check('twenty quick clicks leave at most one popup', left <= 1 && this._popups().length === 0, `${left} left`);
        this._check('the bar is still running', !ended);
        proc.force_exit();
        await until(() => ended && !bar());
        await runDemo(this, GLib.getenv('PROBE_BIN'), {x: X, y: Y, app: X + 70}, Object.assign(() => all().filter(w => w.get_wm_class() === BAR), {all}), sleep, until);
    }
}
