// A Files-shaped (Nautilus 50) libadwaita fixture for gtk4-menus' nested
// tests (tests/files_shaped.rs); run as `gjs -m files_fixture.js`, only
// inside the nested session. It has the menus the module must export and
// the widget-internal popovers it must not (F1), and reports on stderr,
// one `FILES ...` line per event:
//
// Exported (AdwToolbarView > top bar > AdwHeaderBar):
// - the primary menu (primary, open-menu-symbolic): app.about
// - "Arrange" (a label): win.sort radios
// - an icon-only button (view-more-symbolic, no label, no tooltip): the
//   untitled mark; app.reload, and more.show-hidden (a group inserted on
//   the button: proxied)
// Never exported:
// - the path bar (the header bar's title widget) and its right-click
//   GtkPopoverMenu (a gesture, no menu button): pathbar.open-item-new-window,
//   pathbar.open-item-new-tab, pathbar.properties
// - a "Search" menu button with a popover of its own (no model) holding a
//   search entry, an unlabelled GtkMenuButton (search.time-type-changed,
//   targets last_used / last_modified / created) and a GtkHeaderBar with a
//   "Popover Header" menu button (app.popover-header)
// - a GtkSearchBar in the content with a "Search Filter" menu button
//   (app.search-filter)
// - a "Content Menu" button in the content, in no bar (app.content-menu)
//
// FILES_TOOLBARS=1 adds two exported bars: a GtkActionBar as the toolbar
// view's bottom bar with "Tools" (app.tools), and a plain box as a second
// top bar with "Bar Menu" (tooltip; app.bar-menu).
//
// FILES_EDGES=1 (review R-A) adds: a non-primary open-menu-symbolic button
// in the content ("Row Menu", app.row-main: never exported, never the app
// menu); an AdwSplitButton "Split" in the header bar (app.split-menu; its
// dropdown keeps libadwaita's default tooltip); the content in a GtkStack
// whose hidden page has an AdwToolbarView with a "Hidden Page Menu"
// (app.hidden-page; exported only while that page shows); and the whole
// view in a container type named FilesSearchPage (not search UI).
//
// Test-only app actions (never in a menu): test-popup-context (the path
// bar's context menu), test-popup-search (the search popover),
// test-popup-nested (the menu button inside it), test-popdown-all,
// test-nested-model (a new model on the nested button), test-mutate (adds
// By Size to Arrange), test-page-hidden / test-page-main (FILES_EDGES: the
// stack's visible page).
import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
import GObject from 'gi://GObject';
import Gtk from 'gi://Gtk?version=4.0';
import Adw from 'gi://Adw?version=1';

const say = (s) => printerr(`FILES ${s}`);
const EDGES = GLib.getenv('FILES_EDGES') === '1';

GLib.set_application_name('Files Fixture');

function menu(items) {
    const m = new Gio.Menu();
    for (const [label, action, target] of items) {
        const it = Gio.MenuItem.new(label, null);
        it.set_attribute_value('action', new GLib.Variant('s', action));
        if (target !== undefined)
            it.set_attribute_value('target', new GLib.Variant('s', target));
        m.append_item(it);
    }
    return m;
}

function group(widget, prefix, names) {
    const g = new Gio.SimpleActionGroup();
    for (const name of names) {
        const a = new Gio.SimpleAction({name, parameter_type: name === 'time-type-changed' ? new GLib.VariantType('s') : null});
        a.connect('activate', (_a, p) => say(`ACTIVATED ${prefix}.${name}${p ? ` ${p.unpack()}` : ''}`));
        g.add_action(a);
    }
    widget.insert_action_group(prefix, g);
}

// The path bar: buttons, a right-click gesture and the context popover it
// opens (parented to the bar, as Nautilus' NautilusPathBar does).
function pathBar(app) {
    const bar = new Gtk.Box({css_classes: ['linked']});
    bar.append(new Gtk.Button({label: 'Home'}));
    bar.append(new Gtk.Button({label: 'Documents'}));
    group(bar, 'pathbar', ['open-item-new-window', 'open-item-new-tab', 'properties']);
    const ctx = Gtk.PopoverMenu.new_from_model(menu([
        ['Open in New _Window', 'pathbar.open-item-new-window'],
        ['Open in New _Tab', 'pathbar.open-item-new-tab'],
        ['P_roperties', 'pathbar.properties'],
    ]));
    ctx.set_parent(bar);
    const click = new Gtk.GestureClick({button: 3});
    click.connect('pressed', () => ctx.popup());
    bar.add_controller(click);
    app._ctx = ctx;
    return bar;
}

// The search popover: an entry, the date-type dropdown (an unlabelled menu
// button) and a header bar of its own.
function searchButton(app) {
    const box = new Gtk.Box({orientation: Gtk.Orientation.VERTICAL});
    box.append(new Gtk.SearchEntry());
    group(box, 'search', ['time-type-changed']);
    app._nested = new Gtk.MenuButton({
        icon_name: 'pan-down-symbolic',
        menu_model: menu([
            ['Last _Used', 'search.time-type-changed', 'last_used'],
            ['Last _Modified', 'search.time-type-changed', 'last_modified'],
            ['_Created', 'search.time-type-changed', 'created'],
        ]),
    });
    box.append(app._nested);
    const inner = new Gtk.HeaderBar({show_title_buttons: false});
    inner.pack_start(new Gtk.MenuButton({label: 'Popover Header', menu_model: menu([['Inner', 'app.popover-header']])}));
    box.append(inner);
    const popover = new Gtk.Popover({child: box});
    app._search = new Gtk.MenuButton({icon_name: 'system-search-symbolic', tooltip_text: 'Search', popover});
    return app._search;
}

function content() {
    const box = new Gtk.Box({orientation: Gtk.Orientation.VERTICAL});
    const sb = new Gtk.SearchBar();
    const sbBox = new Gtk.Box();
    sbBox.append(new Gtk.SearchEntry());
    sbBox.append(new Gtk.MenuButton({label: 'Search Filter', menu_model: menu([['Filter', 'app.search-filter']])}));
    sb.set_child(sbBox);
    box.append(sb);
    box.append(new Gtk.Label({label: 'gtk4-menus files fixture', vexpand: true}));
    box.append(new Gtk.MenuButton({label: 'Content Menu', menu_model: menu([['Content', 'app.content-menu']])}));
    if (EDGES)
        box.append(new Gtk.MenuButton({icon_name: 'open-menu-symbolic', tooltip_text: 'Row Menu', menu_model: menu([['Row', 'app.row-main']])}));
    return box;
}

// FILES_EDGES: the content as a stack's visible page, beside a hidden page
// with a header bar of its own.
function pages(app) {
    const hidden = new Adw.ToolbarView({content: new Gtk.Label({label: 'hidden page'})});
    const bar = new Adw.HeaderBar();
    bar.pack_start(new Gtk.MenuButton({label: 'Hidden Page Menu', menu_model: menu([['Hidden', 'app.hidden-page']])}));
    hidden.add_top_bar(bar);
    app._stack = new Gtk.Stack();
    app._stack.add_named(content(), 'main');
    app._stack.add_named(hidden, 'hidden');
    app._stack.set_visible_child_name('main');
    return app._stack;
}

const FilesSearchPage = GObject.registerClass({GTypeName: 'FilesSearchPage'}, class FilesSearchPage extends Adw.Bin {});

function buildWindow(app) {
    const win = new Adw.ApplicationWindow({application: app, title: 'Files', default_width: 600, default_height: 400});
    win.add_action(Gio.SimpleAction.new_stateful('sort', new GLib.VariantType('s'), new GLib.Variant('s', 'name')));
    const header = new Adw.HeaderBar();
    header.pack_start(new Gtk.MenuButton({primary: true, icon_name: 'open-menu-symbolic', tooltip_text: 'Main Menu', menu_model: menu([['_About Files Fixture', 'app.about']])}));
    header.set_title_widget(pathBar(app));
    app._arrange = menu([['By _Name', 'win.sort', 'name'], ['By _Date', 'win.sort', 'date']]);
    header.pack_end(new Gtk.MenuButton({label: 'Arrange', menu_model: app._arrange}));
    const more = new Gtk.MenuButton({icon_name: 'view-more-symbolic', menu_model: menu([['_Reload', 'app.reload'], ['Show _Hidden Files', 'more.show-hidden']])});
    group(more, 'more', ['show-hidden']);
    header.pack_end(more);
    header.pack_end(searchButton(app));
    if (EDGES)
        header.pack_end(new Adw.SplitButton({label: 'Split', menu_model: menu([['Split Item', 'app.split-menu']])}));

    const view = new Adw.ToolbarView();
    view.add_top_bar(header);
    if (GLib.getenv('FILES_TOOLBARS') === '1') {
        const top = new Gtk.Box();
        top.append(new Gtk.MenuButton({icon_name: 'document-properties-symbolic', tooltip_text: 'Bar Menu', menu_model: menu([['Bar', 'app.bar-menu']])}));
        view.add_top_bar(top);
        const bottom = new Gtk.ActionBar();
        bottom.pack_start(new Gtk.MenuButton({label: 'Tools', menu_model: menu([['Tool', 'app.tools']])}));
        view.add_bottom_bar(bottom);
    }
    view.set_content(EDGES ? pages(app) : content());
    win.set_content(EDGES ? new FilesSearchPage({child: view}) : view);
    return win;
}

const app = new Adw.Application({application_id: 'com.escapefromny.Gtk4MenusFiles'});
const action = (name, f) => {
    const a = new Gio.SimpleAction({name});
    a.connect('activate', f);
    app.add_action(a);
};
for (const name of ['about', 'reload', 'popover-header', 'search-filter', 'content-menu', 'tools', 'bar-menu', 'row-main', 'split-menu', 'hidden-page'])
    action(name, () => say(`ACTIVATED app.${name}`));
action('test-popup-context', () => {
    app._ctx.popup();
    say('POPUP context');
});
action('test-popup-search', () => {
    app._search.popup();
    say('POPUP search');
});
action('test-popup-nested', () => {
    app._nested.popup();
    say('POPUP nested');
});
action('test-popdown-all', () => {
    app._nested.popdown();
    app._search.popdown();
    app._ctx.popdown();
    say('POPDOWN');
});
action('test-nested-model', () => {
    app._nested.set_menu_model(menu([['_Anytime', 'search.time-type-changed', 'anytime']]));
    say('NESTED-MODEL-SET');
});
for (const page of ['hidden', 'main']) {
    action(`test-page-${page}`, () => {
        app._stack.set_visible_child_name(page);
        say(`PAGE ${page}`);
    });
}
action('test-mutate', () => {
    const it = Gio.MenuItem.new('By _Size', null);
    it.set_attribute_value('action', new GLib.Variant('s', 'win.sort'));
    it.set_attribute_value('target', new GLib.Variant('s', 'size'));
    app._arrange.append_item(it);
    say('MUTATED');
});

app.connect('activate', () => {
    const win = buildWindow(app);
    win.connect('map', () => {
        say('MAPPED');
        GLib.timeout_add(GLib.PRIORITY_DEFAULT, 600, () => {
            say('READY');
            return GLib.SOURCE_REMOVE;
        });
    });
    win.present();
});
app.run([]);
