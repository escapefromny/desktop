//! Finds a window's own menus: the GtkMenuButtons with a model (their own
//! `menu-model`, else their GtkPopoverMenu popover's: G1) that the
//! selection rule (select.rs, F1) exports, with what the module needs to
//! label them. A GtkPopoverMenu that is not a menu button's (a context
//! menu, one a gesture or the app's code opens) is never a source, nor is
//! anything in a page of a GtkStack or AdwViewStack that is not its
//! visible one (review RA2-3).

use crate::buttons::{get_string, has_prop};
use crate::ffi::*;
use crate::glib::{Obj, cs, cstr, type_hierarchy};
use crate::gtk::{gtk4, walk_pruned};
use crate::labels::{AppNames, is_main_menu_icon, menu_button_label};
use crate::log::log;
use crate::select::{self, Kind};

/// The page containers whose hidden pages are skipped, by GType name.
const STACKS: [&str; 2] = ["GtkStack", "AdwViewStack"];

/// One source menu of a window.
#[derive(Debug)]
pub(crate) struct Source {
    pub(crate) model: Ptr,
    /// The widget the app activates the menu's actions from.
    pub(crate) owner: gpointer,
    /// The popover that shows it (watched for map), or NULL.
    pub(crate) popover: gpointer,
    /// The app's primary menu button (`primary` set).
    pub(crate) primary: bool,
    /// A button with the main-menu icon (labels::is_main_menu_icon): the
    /// app's main menu when no primary one is exported (labels::app_role).
    pub(crate) main_icon: bool,
    /// The best label the widget offers (None: untitled; unused for the
    /// one that takes the app role).
    pub(crate) label: Option<String>,
}

/// A window's sources in widget order, primary menus first, then the
/// main-menu icon ones (several may show the same model: the caller
/// dedupes); every GtkMenuButton the rule would export, with a model or
/// not (watched for `notify::menu-model` and `notify::popover`), and the
/// GtkPopoverMenu popovers of those, with a model or not (watched for
/// `notify::menu-model`); and the window's stacks outside any popup
/// (watched for `notify::visible-child`).
#[derive(Debug, Default)]
pub(crate) struct Scan {
    pub(crate) sources: Vec<Source>,
    pub(crate) menu_buttons: Vec<gpointer>,
    pub(crate) popover_menus: Vec<gpointer>,
    pub(crate) stacks: Vec<gpointer>,
}

/// The kinds of `w`'s ancestors, nearest first, up to the window.
///
/// # Safety
/// `w` is a live GtkWidget.
unsafe fn chain(w: gpointer) -> Vec<Kind> {
    let g = gtk4();
    let mut out = Vec::new();
    unsafe {
        let mut a = (g.widget_get_parent)(w);
        while !a.is_null() {
            let parent = (g.widget_get_parent)(a);
            let class = |c: &str| (g.widget_has_css_class)(a, cs(c).as_ptr()) != 0;
            let tv_bar = !parent.is_null()
                && select::is_toolbar_view_bar(
                    &type_hierarchy(parent),
                    class("top-bar"),
                    class("bottom-bar"),
                );
            out.push(select::classify(&type_hierarchy(a), tv_bar));
            a = parent;
        }
    }
    out
}

/// # Safety
/// `w` is a live GTypeInstance.
unsafe fn is_a_any(w: gpointer, types: &[GType]) -> bool {
    types
        .iter()
        .any(|t| unsafe { g_type_check_instance_is_a(w, *t) } != 0)
}

/// Whether `w` is a page of a stack (`stacks`: its types) other than the
/// one it shows (GTK makes the new page the visible child before any
/// transition starts).
///
/// # Safety
/// `w` is a live GtkWidget.
unsafe fn hidden_page(w: gpointer, stacks: &[GType]) -> bool {
    let parent = unsafe { (gtk4().widget_get_parent)(w) };
    if parent.is_null() || !unsafe { is_a_any(parent, stacks) } {
        return false;
    }
    let mut child: gpointer = std::ptr::null_mut();
    unsafe {
        g_object_get(
            parent,
            cs("visible-child").as_ptr(),
            &mut child as *mut gpointer,
            std::ptr::null::<i8>(),
        );
        if !child.is_null() {
            g_object_unref(child);
        }
    }
    child != w
}

/// The label and tooltip of the AdwSplitButton whose dropdown `w` is, if
/// it is one.
///
/// # Safety
/// `w` is a live GtkWidget.
unsafe fn split_button(w: gpointer) -> Option<(String, String)> {
    let g = gtk4();
    unsafe {
        let parent = (g.widget_get_parent)(w);
        let is_split =
            !parent.is_null() && type_hierarchy(parent).iter().any(|t| t == "AdwSplitButton");
        is_split.then(|| {
            let label = if has_prop(parent, "label") {
                get_string(parent, "label")
            } else {
                String::new()
            };
            (label, cstr((g.widget_get_tooltip_text)(parent)))
        })
    }
}

/// The model the menu button `w` shows (select::button_model), its
/// popover (NULL: none) and whether that popover is a GtkPopoverMenu
/// (`pm_t`: its type).
///
/// # Safety
/// `w` is a live GtkMenuButton.
unsafe fn button_model(w: gpointer, pm_t: GType) -> (gpointer, gpointer, bool) {
    let g = gtk4();
    let some = |p: gpointer| (!p.is_null()).then_some(p);
    unsafe {
        let popover = (g.menu_button_get_popover)(w);
        let is_menu = !popover.is_null() && g_type_check_instance_is_a(popover, pm_t) != 0;
        let model = select::button_model(
            some((g.menu_button_get_menu_model)(w)),
            is_menu.then(|| some((g.popover_menu_get_menu_model)(popover))),
        );
        (model.unwrap_or(std::ptr::null_mut()), popover, is_menu)
    }
}

/// Scans `window`.
///
/// # Safety
/// `window` is a live GtkWindow.
pub(crate) unsafe fn scan(window: gpointer) -> Scan {
    let g = gtk4();
    let mb_t = unsafe { (g.menu_button_get_type)() };
    let pm_t = unsafe { (g.popover_menu_get_type)() };
    let stack_types: Vec<GType> = STACKS
        .iter()
        .map(|n| unsafe { g_type_from_name(cs(n).as_ptr()) })
        .filter(|t| *t != 0)
        .collect();
    let mut out = Scan::default();
    unsafe {
        walk_pruned(window, &mut |w| {
            if hidden_page(w, &stack_types) {
                return false;
            }
            if is_a_any(w, &stack_types) {
                if !chain(w).contains(&Kind::Popup) {
                    out.stacks.push(w);
                }
                return true;
            }
            if g_type_check_instance_is_a(w, mb_t) == 0 {
                return true;
            }
            let primary = (g.menu_button_get_primary)(w) != 0;
            let (model, popover, popover_menu) = button_model(w, pm_t);
            let split = split_button(w);
            let label = menu_button_label(
                (
                    &cstr((g.menu_button_get_label)(w)),
                    &cstr((g.widget_get_tooltip_text)(w)),
                ),
                split.as_ref().map(|(l, t)| (l.as_str(), t.as_str())),
            );
            let chain = chain(w);
            if !select::exported(primary, &chain) {
                if !model.is_null() {
                    log!(
                        "  not exported: menu button {label:?} ({})",
                        select::why_not(&chain)
                    );
                }
                return true;
            }
            out.menu_buttons.push(w);
            if popover_menu {
                out.popover_menus.push(popover);
            }
            if !model.is_null() {
                out.sources.push(Source {
                    model,
                    owner: w,
                    popover,
                    primary,
                    main_icon: is_main_menu_icon(&cstr((g.menu_button_get_icon_name)(w))),
                    label,
                });
            }
            true
        });
    }
    out.sources.sort_by_key(|s| (!s.primary, !s.main_icon));
    out
}

/// What GLib and the desktop file know about the app's name.
///
/// # Safety
/// `app` is a live GApplication.
pub(crate) unsafe fn app_names(app: gpointer) -> AppNames {
    let opt = |s: String| (!s.is_empty()).then_some(s);
    unsafe {
        let app_id = opt(cstr(g_application_get_application_id(app)));
        let desktop_name = app_id.as_deref().and_then(|id| {
            let info = Obj::take(g_desktop_app_info_new(
                cs(&format!("{id}.desktop")).as_ptr(),
            ))?;
            opt(cstr(g_app_info_get_name(info.ptr())))
        });
        AppNames {
            desktop_name,
            application_name: opt(cstr(g_get_application_name())),
            prgname: opt(cstr(g_get_prgname())),
            app_id,
        }
    }
}
