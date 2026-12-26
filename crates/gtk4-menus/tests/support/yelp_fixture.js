// A Yelp-shaped (Help 49, GTK 4 + libadwaita) fixture for gtk4-menus'
// nested tests (tests/yelp_shaped.rs); run as `gjs -m yelp_fixture.js`,
// only inside the nested session. Like Yelp's yelp-window.ui, the primary
// menu button has no menu-model: its model lives on a GtkPopoverMenu set
// as the button's popover. It reports on stderr, one `YELP ...` line per
// event.
//
// AdwToolbarView > top bar > AdwHeaderBar:
// - Back / Forward buttons (plain GtkButtons)
// - the primary menu button (primary, open-menu-symbolic, tooltip "Menu",
//   popover = a GtkPopoverMenu with the primary menu and a custom
//   zoom-controls child): exported as the app menu
// - a Search toggle button, bound to a GtkSearchBar (a second top bar)
// - a "Bookmarks" menu button (user-bookmarks-symbolic) whose popover is a
//   plain GtkPopover of custom widgets (a list, Add / Remove Bookmark):
//   never exported
// and a hidden GtkActionBar as the bottom bar.
//
// YELP_EDGES=1 adds, at the header bar's start: a "Popover Label" menu
// button (label, popover = GtkPopoverMenu: app.edge-labelled), an
// icon-only one (no label, no tooltip, popover = GtkPopoverMenu:
// app.edge-untitled, the untitled mark) and one whose GtkPopoverMenu has
// no model (nothing); and in the content a "Content Popover" menu button
// (popover = GtkPopoverMenu, app.edge-content: in no bar, never exported).
//
// Test-only app actions (never in a menu): test-mutate (adds Mutated to
// the primary menu), test-replace-popover (a new GtkPopoverMenu on the
// primary button: Replaced), test-swap-model (a new model on the primary
// button's current GtkPopoverMenu: Swapped; says SWAPPED <n>), test-plain-popover (a plain
// GtkPopover on it), test-empty-popover-menu (a GtkPopoverMenu without a
// model on it), test-popup-bookmarks / test-popdown-bookmarks.
import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
import GObject from 'gi://GObject';
import Gtk from 'gi://Gtk?version=4.0';
import Adw from 'gi://Adw?version=1';

const say = (s) => printerr(`YELP ${s}`);
const EDGES = GLib.getenv('YELP_EDGES') === '1';

GLib.set_application_name('Yelp Fixture');

function section(items) {
    const m = new Gio.Menu();
    for (const [label, action] of items) {
        const it = Gio.MenuItem.new(label, null);
        it.set_attribute_value('action', new GLib.Variant('s', action));
        m.append_item(it);
    }
    return m;
}

// yelp-window.ui's primary-menu: sections, one of them a custom
// placeholder for the zoom controls.
function primaryMenu() {
    const m = new Gio.Menu();
    m.append_section(null, section([
        ['New Window', 'win.yelp-window-new'],
        ['Find in Page…', 'win.yelp-window-find'],
        ['Print…', 'win.yelp-view-print'],
    ]));
    m.append_section(null, section([
        ['Previous Page', 'win.yelp-view-go-previous'],
        ['Next Page', 'win.yelp-view-go-next'],
    ]));
    const zoom = new Gio.Menu();
    const custom = new Gio.MenuItem();
    custom.set_attribute_value('custom', new GLib.Variant('s', 'zoom-controls'));
    zoom.append_item(custom);
    m.append_section(null, zoom);
    m.append_section(null, section([['All Help', 'win.yelp-window-go-all']]));
    m.append_section(null, section([['About Help', 'win.yelp-show-about-dialog']]));
    return m;
}

function zoomControls() {
    const box = new Gtk.Box({homogeneous: true});
    box.append(new Gtk.Button({icon_name: 'zoom-out-symbolic', tooltip_text: 'Shrink Text', action_name: 'app.yelp-application-smaller-text'}));
    box.append(new Gtk.Button({label: '100%', tooltip_text: 'Reset Size', action_name: 'app.yelp-application-reset-text-size'}));
    box.append(new Gtk.Button({icon_name: 'zoom-in-symbolic', tooltip_text: 'Enlarge Text', action_name: 'app.yelp-application-larger-text'}));
    return box;
}

function bookmarksPopover() {
    const box = new Gtk.Box({orientation: Gtk.Orientation.VERTICAL, spacing: 12});
    const list = new Gtk.ListBox({selection_mode: Gtk.SelectionMode.NONE});
    list.append(new Gtk.Label({label: 'Bookmark Row'}));
    box.append(list);
    box.append(new Gtk.Button({label: 'Add Bookmark', action_name: 'win.yelp-bookmark-add'}));
    box.append(new Gtk.Button({label: 'Remove Bookmark', action_name: 'win.yelp-bookmark-remove'}));
    return new Gtk.Popover({child: box, css_classes: ['yelp-bookmark-menu', 'menu']});
}

const popoverButton = (props, model) => new Gtk.MenuButton({...props, popover: Gtk.PopoverMenu.new_from_model(model)});

function buildWindow(app) {
    const win = new Adw.ApplicationWindow({application: app, title: 'Help', default_width: 600, default_height: 400});
    for (const name of ['yelp-window-new', 'yelp-window-find', 'yelp-view-print', 'yelp-view-go-previous',
        'yelp-view-go-next', 'yelp-window-go-all', 'yelp-show-about-dialog', 'yelp-view-go-back',
        'yelp-view-go-forward', 'yelp-bookmark-add', 'yelp-bookmark-remove', 'yelp-mutated',
        'yelp-replaced', 'yelp-swapped']) {
        const a = new Gio.SimpleAction({name});
        a.connect('activate', () => say(`ACTIVATED win.${name}`));
        win.add_action(a);
    }
    const header = new Adw.HeaderBar({title_widget: new Adw.WindowTitle({title: 'Help'})});
    header.pack_start(new Gtk.Button({icon_name: 'go-previous-symbolic', tooltip_text: 'Back', action_name: 'win.yelp-view-go-back'}));
    header.pack_start(new Gtk.Button({icon_name: 'go-next-symbolic', tooltip_text: 'Forward', action_name: 'win.yelp-view-go-forward'}));
    app._primaryMenu = primaryMenu();
    const popover = Gtk.PopoverMenu.new_from_model(app._primaryMenu);
    popover.add_child(zoomControls(), 'zoom-controls');
    app._menuButton = new Gtk.MenuButton({icon_name: 'open-menu-symbolic', tooltip_text: 'Menu', primary: true, popover});
    header.pack_end(app._menuButton);
    const search = new Gtk.ToggleButton({icon_name: 'edit-find-symbolic', tooltip_text: 'Search (Ctrl+S)'});
    header.pack_end(search);
    app._bookmarks = new Gtk.MenuButton({icon_name: 'user-bookmarks-symbolic', tooltip_text: 'Bookmarks', popover: bookmarksPopover()});
    header.pack_end(app._bookmarks);
    if (EDGES) {
        header.pack_start(popoverButton({label: 'Popover Label'}, section([['Labelled', 'app.edge-labelled']])));
        header.pack_start(popoverButton({icon_name: 'view-more-symbolic'}, section([['Untitled', 'app.edge-untitled']])));
        header.pack_start(new Gtk.MenuButton({label: 'No Model', popover: new Gtk.PopoverMenu()}));
    }

    const searchBar = new Gtk.SearchBar({child: new Adw.Clamp({maximum_size: 425, child: new Gtk.SearchEntry()})});
    search.bind_property('active', searchBar, 'search-mode-enabled', GObject.BindingFlags.BIDIRECTIONAL);
    const view = new Adw.ToolbarView({top_bar_style: Adw.ToolbarStyle.RAISED});
    view.add_top_bar(header);
    view.add_top_bar(searchBar);
    const content = new Gtk.Box({orientation: Gtk.Orientation.VERTICAL});
    content.append(new Gtk.Label({label: 'gtk4-menus yelp fixture', vexpand: true}));
    if (EDGES)
        content.append(popoverButton({label: 'Content Popover'}, section([['Content', 'app.edge-content']])));
    view.set_content(content);
    const bottom = new Gtk.ActionBar({visible: false});
    bottom.pack_start(new Gtk.Button({icon_name: 'go-previous-symbolic', tooltip_text: 'Back', action_name: 'win.yelp-view-go-back'}));
    view.add_bottom_bar(bottom);
    win.set_content(view);
    return win;
}

const app = new Adw.Application({application_id: 'com.escapefromny.Gtk4MenusYelp'});
const action = (name, f) => {
    const a = new Gio.SimpleAction({name});
    a.connect('activate', f);
    app.add_action(a);
};
for (const name of ['yelp-application-smaller-text', 'yelp-application-reset-text-size', 'yelp-application-larger-text',
    'edge-labelled', 'edge-untitled', 'edge-content'])
    action(name, () => say(`ACTIVATED app.${name}`));
action('test-mutate', () => {
    app._primaryMenu.append_section(null, section([['_Mutated', 'win.yelp-mutated']]));
    say('MUTATED');
});
action('test-replace-popover', () => {
    app._menuButton.set_popover(Gtk.PopoverMenu.new_from_model(section([['_Replaced', 'win.yelp-replaced']])));
    say('REPLACED');
});
action('test-swap-model', () => {
    app._menuButton.get_popover().set_menu_model(section([['_Swapped', 'win.yelp-swapped']]));
    app._swaps = (app._swaps ?? 0) + 1;
    say(`SWAPPED ${app._swaps}`);
});
action('test-plain-popover', () => {
    app._menuButton.set_popover(new Gtk.Popover({child: new Gtk.Label({label: 'plain'})}));
    say('PLAIN');
});
action('test-empty-popover-menu', () => {
    app._menuButton.set_popover(new Gtk.PopoverMenu());
    say('EMPTY-POPOVER-MENU');
});
action('test-popup-bookmarks', () => {
    app._bookmarks.popup();
    say('POPUP bookmarks');
});
action('test-popdown-bookmarks', () => {
    app._bookmarks.popdown();
    say('POPDOWN bookmarks');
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
