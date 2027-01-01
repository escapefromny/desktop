// What the bar looks like on one wallpaper and another.
import GdkPixbuf from 'gi://GdkPixbuf';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

// In the bar where there is nothing, and the rows through the skull.
const EMPTY = [640, 16], SKULL = [[18, 34], [8, 24]];
const PICTURE = '/usr/share/backgrounds/Resolute_Raccoon_Wallpaper_Light_3840x2160.png';

export async function runLook(t, settings, sleep, until) {
    const wallpaper = new Gio.Settings({schema_id: 'org.gnome.desktop.background'});
    const pixel = (x, y) => new Promise(res => new Shell.Screenshot().pick_color(x, y, (o, r) => {
        const [, c] = o.pick_color_finish(r);
        res((c.red + c.green + c.blue) / 3);
    }));
    // The darkest and lightest there is where the skull is.
    const skull = async () => {
        const seen = [];
        for (let x = SKULL[0][0]; x < SKULL[0][1]; x += 2) {
            for (let y = SKULL[1][0]; y < SKULL[1][1]; y += 2)
                seen.push(await pixel(x, y));
        }
        return [Math.min(...seen), Math.max(...seen)];
    };
    const look = async () => {
        await sleep(1200);
        const [dark, light] = await skull();
        return {bar: Math.round(await pixel(...EMPTY)), dark: Math.round(dark), light: Math.round(light)};
    };
    const plain = color => {
        wallpaper.set_string('picture-options', 'none');
        wallpaper.set_string('primary-color', color);
    };
    const near = (a, b) => Math.abs(a - b) <= 8;
    await t._move(640, 500);

    // The colour a solid bar has: a light desktop's is light, a dark one's black.
    const solid = {light: 236, kde: 228}[GLib.getenv('PROBE_LOOK')] ?? 0;
    let l;
    for (const opacity of [50, 75, 100]) {
        settings.set_int('menubar-opacity', opacity);
        for (const [color, wallpaper] of [['#ffffff', 255], ['#808080', 128], ['#0a0f1a', 17]]) {
            plain(color);
            l = await look();
            const bar = wallpaper + (solid - wallpaper) * opacity / 100;
            t._check(`at ${opacity}% on ${color} it is that much of its own colour, and can be read`,
                near(l.bar, bar) && (bar > 150 ? l.dark < 40 : l.light > 215), {...l, wanted: Math.round(bar)});
        }
    }

    settings.set_int('menubar-opacity', 0);
    plain('#ffe0c0');
    l = await look();
    t._check('at 0% it is only the wallpaper', near(l.bar, (255 + 224 + 192) / 3) && l.dark < 40, l);
    Main.overview.show();
    await until(() => Main.overview.visible && !Main.overview.animationInProgress);
    l = await look();
    t._check('in the overview it has white on it whatever the wallpaper', l.light > 215, l);
    Main.overview.hide();
    await until(() => !Main.overview.visible);

    settings.set_int('menubar-opacity', 50);
    if (GLib.file_test(PICTURE, GLib.FileTest.EXISTS)) {
        wallpaper.set_string('picture-uri', `file://${PICTURE}`);
        wallpaper.set_string('picture-uri-dark', `file://${PICTURE}`);
        wallpaper.set_string('picture-options', 'zoom');
        await sleep(2500);
        await t._shot('look-picture');
    }
    // Stripes show through as they are: nothing is blurred.
    const STRIPE = 8, {width, height} = Main.layoutManager.primaryMonitor;
    const bytes = new Uint8Array(width * height * 3);
    for (let i = 0; i < bytes.length; i++)
        bytes[i] = Math.floor(Math.floor(i / 3) % width / STRIPE) % 2 * 255;
    const file = `${GLib.getenv('PROBE_OUT')}/stripes.png`;
    GdkPixbuf.Pixbuf.new_from_bytes(new GLib.Bytes(bytes), GdkPixbuf.Colorspace.RGB, false, 8, width, height, width * 3)
        .savev(file, 'png', [], []);
    wallpaper.set_string('picture-uri', `file://${file}`);
    wallpaper.set_string('picture-uri-dark', `file://${file}`);
    wallpaper.set_string('picture-options', 'zoom');
    await sleep(2500);
    const at = Math.floor(EMPTY[0] / STRIPE / 2) * STRIPE * 2;
    const [black, white] = [await pixel(at + 4, EMPTY[1]), await pixel(at + STRIPE + 4, EMPTY[1])];
    t._check('the wallpaper shows through the bar sharp', near(black, solid / 2) && near(white, (solid + 255) / 2), {black, white, solid});
    await t._shot('look-stripes');
    for (const key of ['picture-options', 'primary-color', 'secondary-color', 'color-shading-type', 'picture-uri', 'picture-uri-dark'])
        wallpaper.reset(key);
    settings.reset('menubar-opacity');
    await sleep(500);
}
