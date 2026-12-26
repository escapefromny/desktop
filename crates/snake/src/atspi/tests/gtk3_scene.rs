//! The fake window the G1 tests share, shaped like fixture_gtk3_menu.py's
//! tree as dumped headlessly (roles, nesting, key bindings, state bits).

use super::gtk3_fake::*;
use crate::atspi::gtk3::{state, Gtk3MenuClient};
use crate::atspi::{Limits, NodeRef, Timeouts, WindowInfo};

pub struct Scene {
    pub client: Gtk3MenuClient<Gtk3Fake>,
    pub win: WindowInfo,
    pub frame: NodeRef,
    pub header: NodeRef,
    pub content: NodeRef,
    pub main_btn: NodeRef,
    pub main_pop: NodeRef,
    pub stack: NodeRef,
    pub page: NodeRef,
    pub poke: NodeRef,
    pub gated: NodeRef,
    pub grid: NodeRef,
    pub zoom: NodeRef,
    pub zoom_page: NodeRef,
    pub zoom_back: NodeRef,
    pub zoom_in: NodeRef,
    pub tools_pop: NodeRef,
    pub search_pop: NodeRef,
    pub file: NodeRef,
    pub new: NodeRef,
    pub open: NodeRef,
    pub toolbar: NodeRef,
    pub recent_one: NodeRef,
}

pub fn scene() -> Scene {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.9", 77, "Snake Fixture");
    let header = t.add(&frame, PANEL, "", ON);
    let main_btn = t.item(&header, TOGGLE_BUTTON, "Main Menu", ON, "");
    let tools_btn = t.item(&header, TOGGLE_BUTTON, "Tools", ON, "<Alt>t");
    let search_btn = t.item(&header, TOGGLE_BUTTON, "Search", ON, "");
    let content = t.add(&frame, FILLER, "", ON);

    // GtkMenuBar: File (New, Open disabled, ---, Show Toolbar, Recent ▸).
    let bar = t.add(&content, MENU_BAR, "", ON);
    let file = t.item(&bar, MENU, "File", ON, "<Alt>f;<Alt>f;");
    let new = t.item(&file, MENU_ITEM, "New", ON, "n;<Alt>f:n;<Control>n");
    let open = t.add(&file, MENU_ITEM, "Open", 0);
    t.set_actions::<&str>(&open, vec![]);
    t.add(&file, SEPARATOR, "", ON);
    let toolbar = t.item(
        &file,
        CHECK_MENU_ITEM,
        "Show Toolbar",
        ON | state::CHECKED,
        "t;<Alt>f:t;",
    );
    let recent = t.item(&file, MENU, "Recent", ON, "r;<Alt>f:r;");
    let recent_one = t.item(
        &recent,
        MENU_ITEM,
        "Recent One",
        ON,
        "o;<Alt>f:r:o;<Control><Shift>R",
    );
    t.add(&content, LABEL, "content", ON);

    // GtkPopoverMenu: stack → page → box → sections.
    let main_pop = t.add(&frame, PANEL, "", ON);
    t.popup_for(&main_pop, &main_btn);
    let stack = t.add(&main_pop, PANEL, "", ON);
    let page = t.add(&stack, FILLER, "", ON);
    let bx = t.add(&page, FILLER, "", ON);
    let sec1 = t.add(&bx, FILLER, "", ON);
    let s1 = t.add(&sec1, FILLER, "", ON);
    let poke = t.item(&s1, PUSH_BUTTON, "Poke", ON, "<Alt>p");
    let gated = t.item(&s1, PUSH_BUTTON, "Gated Thing", 0, "<Alt>g");
    t.item(&s1, PUSH_BUTTON, "Unlock Gated", ON, "<Alt>u");
    let sec2 = t.add(&bx, FILLER, "", ON);
    let head = t.add(&sec2, FILLER, "", ON);
    t.add(&head, SEPARATOR, "", ON);
    t.add(&head, LABEL, "Display", ON);
    t.add(&head, SEPARATOR, "", ON);
    let s2 = t.add(&sec2, FILLER, "", ON);
    let grid = t.item(&s2, CHECK_BOX, "Show Grid", ON, "<Alt>g");
    t.item(&s2, RADIO_BUTTON, "Mode A", ON, "<Alt>a");
    t.item(&s2, RADIO_BUTTON, "Mode B", ON, "<Alt>b");
    let sec3 = t.add(&bx, FILLER, "", ON);
    t.add(&sec3, SEPARATOR, "", ON);
    let s3 = t.add(&sec3, FILLER, "", ON);
    let zoom = t.item(&s3, PUSH_BUTTON, "Zoom", ON, "<Alt>z");
    // The submenu page exists but GtkStack shows only the visible page.
    let zoom_page = t.add(&stack, FILLER, "", ON);
    let zoom_back = t.item(&zoom_page, PUSH_BUTTON, "Zoom", ON, "");
    let zb = t.add(&zoom_page, FILLER, "", ON);
    let zoom_in = t.item(&zb, PUSH_BUTTON, "Zoom In", ON, "<Alt>i");
    t.item(&zb, PUSH_BUTTON, "Zoom Out", ON, "<Alt>o");
    t.detach(&zoom_page);
    t.effect(&zoom, &stack, vec![zoom_page.clone()]);
    t.effect(&zoom_back, &stack, vec![page.clone()]);

    let tools_pop = t.add(&frame, PANEL, "", ON);
    t.popup_for(&tools_pop, &tools_btn);
    let ts = t.add(&tools_pop, PANEL, "", ON);
    let tp = t.add(&ts, FILLER, "", ON);
    let tb = t.add(&tp, FILLER, "", ON);
    t.item(&tb, PUSH_BUTTON, "Tool One", ON, "<Alt>o");
    t.item(&tb, PUSH_BUTTON, "Tool Two", ON, "<Alt>t");

    // A widget popover: an entry and a button. Not a menu.
    let search_pop = t.add(&frame, PANEL, "", ON);
    t.popup_for(&search_pop, &search_btn);
    let sb = t.add(&search_pop, FILLER, "", ON);
    t.add(&sb, TEXT, "", ON);
    t.item(&sb, PUSH_BUTTON, "Go", ON, "");

    let win = WindowInfo {
        window_id: 3,
        pid: 77,
        app_id: "org.example.SnakeFixture".into(),
        title: "Snake Fixture".into(),
    };
    Scene {
        client: Gtk3MenuClient::with_tree(t, Limits::default()),
        win,
        frame,
        header,
        content,
        main_btn,
        main_pop,
        stack,
        page,
        poke,
        gated,
        grid,
        zoom,
        zoom_page,
        zoom_back,
        zoom_in,
        tools_pop,
        search_pop,
        file,
        new,
        open,
        toolbar,
        recent_one,
    }
}

impl Scene {
    pub fn fake(&self) -> &Gtk3Fake {
        self.client.tree_for_tests()
    }

    pub fn with_timeouts(mut self, timeouts: Timeouts) -> Self {
        self.client = self.client.with_timeouts(timeouts);
        self
    }
}

/// A compact rendering of items for assertions: `label[flags]`, with
/// `---` separators, `#heading`, and `(...)` submenus. Flags: `-` disabled,
/// `x`/`o` checked/unchecked, `?` state unknown, mnemonic after `_`.
pub fn render(items: &[crate::atspi::gtk3::Gtk3Item]) -> String {
    use crate::atspi::gtk3::ItemKind::*;
    items
        .iter()
        .map(|i| {
            let mut s = match &i.kind {
                Separator => return "---".to_string(),
                Heading => return format!("#{}", i.label),
                _ => i.label.clone(),
            };
            if let Some(m) = i.mnemonic {
                s.push('_');
                s.push(m);
            }
            if !i.enabled {
                s.push('-');
            }
            match &i.kind {
                Check { checked } | Radio { checked } => s.push(match checked {
                    Some(true) => 'x',
                    Some(false) => 'o',
                    None => '?',
                }),
                Submenu(kids) => s.push_str(&format!("({})", render(kids))),
                _ => {}
            }
            s
        })
        .collect::<Vec<_>>()
        .join(" ")
}
