// A GTK 4 fixture app for gtk4-menus' nested tests (tests/nested.rs); run
// as `gjs -m fixture.js`, only inside the nested session. It has the menu
// shapes the module handles, and reports on stderr (unbuffered), one
// `FIXTURE ...` line per event:
//
// - a primary menu button (app.preferences, app.about, the class action
//   fixture.hello, the property action fixture.compact)
// - "View Options" (tooltip): search-options.case-sensitive (a stateful
//   action in a group inserted on the header bar) and win.mode radios
// - an icon-only button (view-sort-descending-symbolic, untitled): win.sort radios,
//   and two items labelled Wrap (_Wrap: search-options.wrap, Wrap:
//   app.wrap-legacy), so the module cannot tell their menu items apart
// - "Lazy": a button with no model until its first popup (create-popup-func)
// - two duplicates of View Options: the same model, and an identical copy
// - an empty menu button
// - "Edit" (tooltip): edit.copy, a group inserted on the button itself
// - a context menu (GtkPopoverMenu on a label) with context.copy: never
//   exported (F1: not a menu button's); the label is the visible page of a
//   GtkStack whose other page is empty
//
// Test-only app actions (never in a menu): test-popup / test-popdown (the
// View Options popover), test-popup-context (the label's context menu),
// test-switch-page (the stack's other page), test-popup-lazy, test-mutate (adds By Size to the
// sort menu and removes the Wrap item of app.wrap-legacy), test-dump (the
// widget tree), test-replace-edit (a new Edit button whose edit.copy
// says NEW; the old one is kept alive), test-second-window /
// test-close-second (a second window with only a primary menu, "Second
// Only"), test-active (the active window's title), test-own-menubar (the
// app sets a menubar of its own, "Own"; dumps the tree 600 ms later).
// FIXTURE_DUMP=1 dumps the tree once after the first map.
// FIXTURE_LATE_LOAD=<dir> loads the GIO modules in <dir> by hand,
// FIXTURE_LATE_WHEN=before-realize (default) or after-map.
// FIXTURE_SHOW_MENUBAR=construct makes the window with show-menubar TRUE,
// =late sets it TRUE after the window joined the app.
// FIXTURE_OWN_MENUBAR=startup: the app sets its own menubar ("Own Early")
// in startup, before any window.
import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
import GObject from 'gi://GObject';
import Gtk from 'gi://Gtk?version=4.0';

const say = (s) => printerr(`FIXTURE ${s}`);

GLib.set_application_name('Menus Fixture');

const FixtureWindow = GObject.registerClass({
    Properties: {
        compact: GObject.ParamSpec.boolean('compact', '', '', GObject.ParamFlags.READWRITE, false),
    },
}, class FixtureWindow extends Gtk.ApplicationWindow {
    get compact() {
        return this._compact ?? false;
    }

    set compact(v) {
        if (this.compact === v)
            return;
        this._compact = v;
        this.notify('compact');
        say(`STATE compact ${v}`);
    }
});
FixtureWindow.install_property_action('fixture.compact', 'compact');
FixtureWindow.install_action('fixture.hello', null, () => say('ACTIVATED fixture.hello'));

function menu(sections) {
    const m = new Gio.Menu();
    for (const items of sections) {
        const s = new Gio.Menu();
        for (const [label, action, target] of items) {
            const it = Gio.MenuItem.new(label, null);
            it.set_attribute_value('action', new GLib.Variant('s', action));
            if (target !== undefined)
                it.set_attribute_value('target', new GLib.Variant('s', target));
            s.append_item(it);
        }
        m.append_section(null, s);
    }
    return m;
}

const viewItems = () => [
    [['_Case Sensitive', 'search-options.case-sensitive']],
    [['Basic', 'win.mode', 'basic'], ['Advanced', 'win.mode', 'advanced']],
];

function stateful(group, name, initial, type) {
    const a = Gio.SimpleAction.new_stateful(name, type ? new GLib.VariantType(type) : null, initial);
    a.connect('notify::state', () => say(`STATE ${name} ${a.state.print(false)}`));
    group.add_action(a);
    return a;
}

// A menubar of the app's own: one submenu `label`.
function ownMenubar(label) {
    const m = new Gio.Menu();
    m.append_submenu(label, menu([[['About', 'app.about']]]));
    return m;
}

// The window's child: a label with a context menu (GtkPopoverMenu) whose
// context.copy (a group inserted on the label) says `line`.
function contextLabel() {
    const label = new Gtk.Label({label: 'gtk4-menus fixture'});
    const ctx = new Gio.SimpleActionGroup();
    const copy = new Gio.SimpleAction({name: 'copy'});
    copy.connect('activate', () => say('ACTIVATED context.copy'));
    ctx.add_action(copy);
    label.insert_action_group('context', ctx);
    const popover = Gtk.PopoverMenu.new_from_model(menu([[['Copy', 'context.copy']]]));
    popover.set_parent(label);
    label._popover = popover;
    return label;
}

// The header bar's Edit menu button: edit.copy (a group inserted on the
// button) says `line`.
function editButton(line) {
    const b = new Gtk.MenuButton({icon_name: 'edit-copy-symbolic', tooltip_text: 'Edit', menu_model: menu([[['Copy', 'edit.copy']]])});
    const group = new Gio.SimpleActionGroup();
    const copy = new Gio.SimpleAction({name: 'copy'});
    copy.connect('activate', () => say(line));
    group.add_action(copy);
    b.insert_action_group('edit', group);
    return b;
}

function buildWindow(app) {
    const show = GLib.getenv('FIXTURE_SHOW_MENUBAR');
    const win = new FixtureWindow({
        application: app, title: 'Fixture', default_width: 600, default_height: 400,
        show_menubar: show === 'construct',
    });
    if (show === 'late')
        win.set_show_menubar(true);
    stateful(win, 'mode', new GLib.Variant('s', 'basic'), 's');
    stateful(win, 'sort', new GLib.Variant('s', 'name'), 's');

    const header = new Gtk.HeaderBar();
    const search = new Gio.SimpleActionGroup();
    stateful(search, 'case-sensitive', new GLib.Variant('b', false), null);
    stateful(search, 'wrap', new GLib.Variant('b', false), null);
    header.insert_action_group('search-options', search);

    const main = menu([
        [['_Preferences', 'app.preferences'], ['_About Menus Fixture', 'app.about']],
        [['Compact', 'fixture.compact'], ['Say Hello', 'fixture.hello']],
    ]);
    const view = menu(viewItems());
    app._sort = menu([
        [['By Name', 'win.sort', 'name'], ['By Date', 'win.sort', 'date']],
        [['_Wrap', 'search-options.wrap'], ['Wrap', 'app.wrap-legacy']],
    ]);
    const button = (props) => {
        const b = new Gtk.MenuButton(props);
        header.pack_start(b);
        return b;
    };
    button({primary: true, icon_name: 'open-menu-symbolic', tooltip_text: 'Main Menu', menu_model: main});
    app._view = button({icon_name: 'view-more-symbolic', tooltip_text: 'View Options', menu_model: view});
    button({icon_name: 'view-sort-descending-symbolic', menu_model: app._sort});
    button({icon_name: 'view-more-symbolic', tooltip_text: 'View Again', menu_model: view});
    button({icon_name: 'view-more-symbolic', tooltip_text: 'View Copy', menu_model: menu(viewItems())});
    button({icon_name: 'list-add-symbolic', tooltip_text: 'Empty', menu_model: new Gio.Menu()});
    app._lazy = button({icon_name: 'document-open-recent-symbolic', tooltip_text: 'Lazy'});
    app._lazy.set_create_popup_func((b) => {
        if (!b.menu_model) {
            b.set_menu_model(menu([[['Lazy Item', 'app.lazy']]]));
            say('LAZY-MODEL-SET');
        }
    });
    app._edit = editButton('ACTIVATED edit.copy');
    header.pack_start(app._edit);
    app._header = header;
    win.set_titlebar(header);

    // The content in a stack whose other page is empty (test-switch-page):
    // a visible-child change the module watches.
    app._pages = new Gtk.Stack();
    app._label = contextLabel();
    app._pages.add_named(app._label, 'main');
    app._pages.add_named(new Gtk.Label({label: 'other page'}), 'other');
    win.set_child(app._pages);
    return win;
}

function dump(win) {
    const lines = [];
    const walk = (w, depth) => {
        const extra = w instanceof Gtk.Widget && 'role' in w && 'text' in w ? ` text=${w.text} role=${w.role} active=${w.active}` : '';
        lines.push(`${'  '.repeat(depth)}${GObject.type_name(w.constructor.$gtype)} v=${w.get_visible()} m=${w.get_mapped()} ${w.get_width()}x${w.get_height()}${extra}`);
        for (let c = w.get_first_child(); c; c = c.get_next_sibling())
            walk(c, depth + 1);
    };
    walk(win, 0);
    say(`SHOW-MENUBAR ${win.get_show_menubar()}`);
    say(`DUMP-BEGIN ${lines.length}`);
    for (const l of lines)
        say(`TREE ${l}`);
    say('DUMP-END');
}

function lateLoad(when) {
    const dir = GLib.getenv('FIXTURE_LATE_LOAD');
    if (dir && (GLib.getenv('FIXTURE_LATE_WHEN') ?? 'before-realize') === when) {
        // What GIO does for GIO_EXTRA_MODULES: no cache there, so eager.
        Gio.io_modules_scan_all_in_directory(dir);
        say(`LATE-LOAD ${when}`);
    }
}

const app = new Gtk.Application({application_id: 'com.escapefromny.Gtk4MenusFixture'});
const action = (name, f) => {
    const a = new Gio.SimpleAction({name});
    a.connect('activate', f);
    app.add_action(a);
};
action('preferences', () => say('ACTIVATED app.preferences'));
action('about', () => say('ACTIVATED app.about'));
action('test-popup', () => app._view.popup());
action('test-popup-context', () => {
    app._label._popover.popup();
    say('POPUP context');
});
action('test-popdown', () => app._view.popdown());
action('test-switch-page', () => {
    app._pages.set_visible_child_name(app._pages.visible_child_name === 'main' ? 'other' : 'main');
    say(`PAGE ${app._pages.visible_child_name}`);
});
action('test-popup-lazy', () => app._lazy.popup());
action('wrap-legacy', () => say('ACTIVATED app.wrap-legacy'));
action('lazy', () => say('ACTIVATED app.lazy'));
action('test-mutate', () => {
    const it = Gio.MenuItem.new('By Size', null);
    it.set_attribute_value('action', new GLib.Variant('s', 'win.sort'));
    it.set_attribute_value('target', new GLib.Variant('s', 'size'));
    app._sort.append_item(it);
    app._sort.get_item_link(1, 'section').remove(1);
    say('MUTATED');
});
action('test-dump', () => dump(app.get_active_window()));
action('test-replace-edit', () => {
    app._oldEdit = app._edit; // alive, detached: a stale target would still answer
    app._header.remove(app._edit);
    app._edit = editButton('ACTIVATED edit.copy NEW');
    app._header.pack_start(app._edit);
    say('EDIT REPLACED');
});
action('test-second-window', () => {
    const w = new Gtk.ApplicationWindow({application: app, title: 'Second', default_width: 300, default_height: 200});
    const header = new Gtk.HeaderBar();
    header.pack_start(new Gtk.MenuButton({
        primary: true, icon_name: 'open-menu-symbolic', menu_model: menu([[['Second Only', 'app.about']]]),
    }));
    w.set_titlebar(header);
    w.connect('map', () => GLib.timeout_add(GLib.PRIORITY_DEFAULT, 600, () => {
        say('SECOND READY');
        return GLib.SOURCE_REMOVE;
    }));
    app._second = w;
    w.present();
});
action('test-close-second', () => {
    app._second.destroy();
    app._second = null;
    say('SECOND CLOSED');
});
action('test-active', () => say(`ACTIVE ${app.get_active_window()?.title}`));
action('test-own-menubar', () => {
    const win = app.get_active_window();
    app.set_menubar(ownMenubar('Own'));
    say(`OWN SET show=${win.get_show_menubar()}`);
    GLib.timeout_add(GLib.PRIORITY_DEFAULT, 600, () => {
        dump(win);
        return GLib.SOURCE_REMOVE;
    });
});
if (GLib.getenv('FIXTURE_OWN_MENUBAR') === 'startup')
    app.connect('startup', () => app.set_menubar(ownMenubar('Own Early')));

app.connect('activate', () => {
    const win = buildWindow(app);
    app._first = win;
    lateLoad('before-realize');
    win.connect('map', () => {
        say('MAPPED');
        GLib.timeout_add(GLib.PRIORITY_DEFAULT, 600, () => {
            lateLoad('after-map');
            if (GLib.getenv('FIXTURE_DUMP'))
                dump(win);
            say('READY');
            return GLib.SOURCE_REMOVE;
        });
    });
    win.present();
});
app.run([]);
