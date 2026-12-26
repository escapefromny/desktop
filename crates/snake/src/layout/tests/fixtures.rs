//! Real action lists and shortcuts from the spike apps: AT-SPI lists from
//! F2, P0.6 and P0.4; shortcuts dialogs extracted from the installed
//! binaries on devpc (gnome-text-editor's `.gresource.editor` section,
//! Loupe's and Papers' embedded GVDB blobs), titles and accelerators as
//! written there.

/// Text Editor's frame: the 35 actions of F2 and P0.6, in P0.6's order.
pub(crate) const TEXT_EDITOR_FRAME: &[&str] = &[
    "page.move-right", "settings.show-right-margin", "page.save-as", "win.show-preferences",
    "win.close-current-page", "page.move-to-new-window", "settings.spellcheck",
    "win.close-other-pages", "session.new-draft", "win.focus-search", "default.activate",
    "settings.discover-settings", "window.minimize", "win.open", "page.begin-search",
    "win.toggle-fullscreen", "win.close-page-or-window", "win.fullscreen", "page.copy-all",
    "page.print", "page.zoom-in", "window.close", "settings.wrap-text", "settings.auto-indent",
    "page.move-left", "page.change-encoding", "page.save", "page.zoom-out", "page.confirm-save",
    "win.show-primary-menu", "page.begin-replace", "window.toggle-maximized",
    "page.change-language", "page.infobar-discard-changes", "settings.show-line-numbers",
];

/// Text Editor's focused text widget after typing (P0.6): the Edit actions.
pub(super) const TEXT_EDITOR_TEXT_VIEW: &[&str] = &[
    "clipboard.cut", "clipboard.copy", "clipboard.paste", "selection.delete",
    "selection.select-all", "misc.insert-emoji", "text.undo", "text.redo", "buffer.select-line",
    "buffer.delete-line", "buffer.duplicate-line", "page.zoom-in", "page.zoom-out",
    "spelling.add", "spelling.ignore", "misc.toggle-overwrite",
];

/// Loupe's frame with no image open (P0.4).
pub(super) const LOUPE_FRAME: &[&str] = &[
    "default.activate", "win.image-left-instant", "win.image-right-instant", "win.pan-left",
    "win.pan-right", "win.pan-up", "win.pan-down", "window.minimize", "window.toggle-maximized",
    "window.close",
];

/// Loupe's `LpImageWindow` child node, no image open (P0.4).
pub(super) const LOUPE_CHILD: &[&str] = &[
    "win.about", "win.delete", "win.first", "win.image-left", "win.image-right", "win.last",
    "win.leave-fullscreen", "win.next", "win.open", "win.previous",
];

/// What Loupe's child adds with an image open (its menu's image actions).
pub(super) const LOUPE_CHILD_IMAGE: &[&str] = &["win.print", "win.trash", "win.set-background", "win.copy-image"];

/// Papers' frame with no document (P0.4).
pub(super) const PAPERS_FRAME: &[&str] = &[
    "win.open", "win.fullscreen", "win.presentation", "win.night-mode", "win.close", "win.escape",
    "window.minimize", "window.toggle-maximized", "window.close", "default.activate",
];

/// Papers' `doc.*` actions from its document menu, once a document is open.
pub(super) const PAPERS_DOC: &[&str] = &[
    "doc.print", "doc.save-as", "doc.open-copy", "doc.continuous", "doc.rotate-right",
    "doc.show-properties",
];

/// Files' selection-dependent `view.*` actions named in F2 and Safety.
pub(super) const FILES_SELECTION: &[&str] = &[
    "view.copy", "view.cut", "view.rename", "view.move-to-trash", "view.delete-permanently-shortcut",
    "view.open-with-default-application",
];

/// Destructive actions seen in the spikes (Safety, P0.4, P0.6).
pub(super) const DESTRUCTIVE: &[&str] = &[
    "app.kill", "win.kill-app-process", "win.power-off", "win.format-disk", "win.treeview-trash",
    "view.delete-permanently-shortcut", "processes.kill-process", "applications.kill-app",
    "win.delete", "win.trash", "view.move-to-trash", "selection.delete",
    "page.infobar-discard-changes", "win.close-other-pages",
];

/// (title, accelerator) from Text Editor's shortcuts dialog: all 51.
pub(super) const TEXT_EDITOR_SHORTCUTS: &[(&str, &str)] = &[
    ("New window", "<control>n"), ("Move document to new window", "<control><shift>n"),
    ("Move to next tab", "<ctrl>Page_Down"), ("Move to previous tab", "<ctrl>Page_Up"),
    ("Reorder after next tab", "<ctrl><shift>Page_Down"),
    ("Reorder before previous tab", "<ctrl><shift>Page_Up"),
    ("Restore previously closed tab", "<ctrl><shift>t"), ("Zoom In", "<ctrl>plus"),
    ("Zoom Out", "<ctrl>minus"), ("Reset Zoom", "<ctrl>0"), ("New document", "<control>t"),
    ("Browse to open document", "<control>o"), ("Find document by name", "<control>k"),
    ("Save", "<control>s"), ("Save As", "<control><shift>s"), ("Find/Replace", "<control>f"),
    ("Close document", "<control>w"), ("Open document properties", "F9"),
    ("Copy selected text to clipboard", "<ctrl>c"), ("Cut selected text to clipboard", "<ctrl>x"),
    ("Paste text from clipboard", "<ctrl>v"), ("Copy all to clipboard", "<control><shift>c"),
    ("Copy current line down", "<control><alt>d"), ("Undo previous command", "<ctrl>z"),
    ("Redo previous command", "<ctrl><shift>z"), ("Insert emoji into document", "<ctrl>period"),
    ("Search within the document", "<ctrl>f"),
    ("Search and replace within the document", "<ctrl>h"),
    ("Increment number at cursor", "<ctrl><shift>a"), ("Decrement number at cursor", "<ctrl><shift>x"),
    ("Toggle overwrite", "Insert"), ("Toggle visibility of insertion caret", "F7"),
    ("Select all", "<ctrl>a"), ("Unselect all", "<ctrl><shift>a"), ("Select current line", "<ctrl>l"),
    ("Move to beginning of document", "<ctrl>Home"), ("Move to end of document", "<ctrl>End"),
    ("Move to start of previous paragraph", "<ctrl>Up"), ("Move to end of next paragraph", "<ctrl>Down"),
    ("Move current or selected lines up", "<alt>Up"), ("Move current or selected lines down", "<alt>Down"),
    ("Go to line", "<ctrl>i"), ("Delete from cursor to word start", "<ctrl>BackSpace"),
    ("Delete from cursor to word end", "<ctrl>Delete"),
    ("Delete from cursor to paragraph start", "<ctrl><shift>BackSpace"),
    ("Delete from cursor to paragraph end", "<ctrl><shift>Delete"), ("Delete the current line", "<ctrl>d"),
    ("Show preferences", "<ctrl>comma"), ("Show keyboard shortcuts", "<ctrl>question"),
    ("Show help", "F1"), ("Toggle text wrapping", "<Alt>w"),
];

/// (title, accelerator, action name) from Loupe's shortcuts dialog: all 40.
pub(super) const LOUPE_SHORTCUTS: &[(&str, &str, &str)] = &[
    ("Copy Image or Selected Text to Clipboard", "<Ctrl>C", ""), ("Move Image to Trash", "Delete", ""),
    ("Permanently Delete Image", "<Shift>Delete", ""), ("Open Image with Other App", "<Ctrl><Shift>O", ""),
    ("Set as Background", "<Ctrl>F8", ""), ("New Window", "", "app.new-window"),
    ("Open Help", "", "app.help"), ("Show Keyboard Shortcuts", "", "app.shortcuts"),
    ("Close Window", "", "window.close"), ("Quit", "", "app.quit"), ("Next Image", "Right", ""),
    ("Previous Image", "Left", ""), ("Next Image", "Left", ""), ("Previous Image", "Right", ""),
    ("First Image", "Home", ""), ("Last Image", "End", ""), ("Rotate Clockwise", "<Ctrl>R", ""),
    ("Rotate Counterclockwise", "<Ctrl><Shift>R", ""), ("Zoom In", "<Ctrl>plus plus", ""),
    ("Zoom Out", "<Ctrl>minus minus", ""), ("Best Fit", "<Ctrl>0 0", ""), ("Original Scale", "<Ctrl>1 1", ""),
    ("200% Scale", "<Ctrl>2 2", ""), ("Pan Left", "<Ctrl>Left", ""), ("Pan Right", "<Ctrl>Right", ""),
    ("Pan Up", "<Ctrl>Up", ""), ("Pan Down", "<Ctrl>Down", ""), ("Toggle Fullscreen", "F11", ""),
    ("Leave Fullscreen", "Escape", ""), ("Toggle Image Properties", "<Alt>Return F9", ""),
    ("Show Main Menu", "F10", ""), ("Open Editing View", "E", ""), ("Replace Original", "<Ctrl>S", ""),
    ("Save As", "<Ctrl><Shift>S", ""), ("Cancel", "Escape", ""), ("Rotate Clockwise", "<Ctrl>R", ""),
    ("Rotate Counterclockwise", "<Ctrl><Shift>R", ""), ("Mirror Horizontally", "H", ""),
    ("Mirror Vertically", "V", ""), ("Apply Crop", "<Ctrl>Return", ""),
];

/// (title, accelerator, action name) from Papers' shortcuts dialog: all 56.
pub(super) const PAPERS_SHORTCUTS: &[(&str, &str, &str)] = &[
    ("Open Document", "", "win.open"), ("Open Copy of Current Document", "<Ctrl><Shift>N", ""),
    ("Open With…", "<Ctrl><Shift>O", ""), ("Save Copy of Current Document", "<Ctrl>S <Ctrl><Shift>S", ""),
    ("Print Current Document", "<Ctrl>P", ""), ("Close Current Document Window", "", "win.close"),
    ("Fullscreen", "", "win.fullscreen"), ("Enter Presentation Mode", "", "win.presentation"),
    ("Side Pane", "F9", ""), ("Caret Navigation", "F7", ""), ("Copy", "<Ctrl>C <Ctrl>Insert", ""),
    ("Select All", "<Ctrl>A", ""), ("Rotate Page 90 Degrees Counter-Clockwise", "<Ctrl>Left", ""),
    ("Rotate Page 90 Degrees Clockwise", "<Ctrl>Right", ""), ("Zoom In", "<Primary>plus plus", ""),
    ("Zoom Out", "<Primary>minus minus", ""), ("Normal Size", "<Primary>0", ""),
    ("Zoom In (Alternative)", "<Primary>equal equal", ""), ("Fit Page", "f", ""), ("Fit Width", "w", ""),
    ("Automatic Zoom", "a", ""), ("Move Around Page", "Left Up Down Right", ""),
    ("Move Up/Down Page Several Lines", "Page_Up Page_Down", ""), ("Previous Page", "p <Ctrl>Page_Up", ""),
    ("Next Page", "n <Ctrl>Page_Down", ""), ("Go to Page Number", "<Ctrl>L", ""),
    ("Previous Page (Fast)", "<Shift>Page_Up", ""), ("Next Page (Fast)", "<Shift>Page_Down", ""),
    ("Previous Visited Page", "<alt>P Back", ""), ("Next Visited Page", "<alt>N Forward", ""),
    ("Go to Page Beginning/End", "Home End", ""), ("Go to Document Start", "<Primary>Home", ""),
    ("Go to Document End", "<Primary>End", ""), ("Add Bookmark", "<Ctrl>d", ""),
    ("Remove Bookmark", "<Ctrl><Shift>d", ""), ("Night Mode", "", "win.night-mode"),
    ("Continuous Scrolling", "c", ""), ("Dual Page", "d", ""), ("Odd Pages Left", "o", ""),
    ("Document Properties", "<Alt>Return", ""), ("Add Text Annotation", "S", ""), ("Highlight Text", "h", ""),
    ("Strikethrough Text", "k", ""), ("Wavy/Squiggly Underline Text", "q", ""), ("Underline Text", "u", ""),
    ("Digital Signing", "<Ctrl><Alt>s", "doc.digital-signing"), ("Find", "<Primary>F slash", ""),
    ("Find Next", "<Ctrl>G F3", ""), ("Find Previous", "<Ctrl><Shift>G <Shift>F3", ""),
    ("Help", "", "app.help"), ("Menu", "F10", ""), ("Keyboard Shortcuts", "", "app.shortcuts"),
    ("New Window", "", "app.new"), ("Close Window", "", "win.close"), ("Black Screen", "b period", ""),
    ("White Screen", "w", ""),
];
