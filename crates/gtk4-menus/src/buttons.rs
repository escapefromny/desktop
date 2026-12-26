//! The widgets GTK built for the app's own menus, by action: what a proxy
//! mirrors its enabled and toggle state from (P2-4).
//!
//! GTK 4.22's GtkModelButton (a popover menu item) has no actionable
//! action name: a GtkMenuTrackerItem drives its `text`, `role`, `active`
//! and sensitivity. So a popover's items are matched to actions by their
//! `text` against the labels of the model that popover shows (mnemonic
//! underscores dropped: the button's `text` has none); a label that two
//! different actions share in one model is not matched. The
//! module only reads what the app built; it never builds a popover.

use std::collections::HashMap;

use crate::ffi::*;
use crate::glib::{cs, cstr, type_name};
use crate::gtk::{gtk4, walk};
use crate::model::Menu;

/// What a proxy mirrors: the widget and what it shows now.
#[derive(Debug)]
pub(crate) struct Button {
    pub(crate) widget: gpointer,
    pub(crate) enabled: bool,
    /// The state of a check item (None: not a check item).
    pub(crate) toggle: Option<bool>,
}

/// The buttons of one refill. A GtkModelButton belongs to the source whose
/// popover shows it, so it is found by that source's owner and the action:
/// two widgets that show the same menu each mirror their own.
#[derive(Debug, Default)]
pub(crate) struct Buttons {
    /// GtkModelButtons, by (owner of the source, action).
    by_owner: HashMap<(usize, String), Button>,
    /// Other actionable widgets of the window, by action (enabled only).
    any: HashMap<String, Button>,
}

impl Buttons {
    /// The button for `action` in the menu `owner` shows, else the
    /// window's actionable widget for it.
    pub(crate) fn get(&self, owner: gpointer, action: &str) -> Option<&Button> {
        self.by_owner
            .get(&(owner as usize, action.to_string()))
            .or_else(|| self.any.get(action))
    }
}

/// GtkModelButton's `role` for a check item (GtkButtonRole CHECK).
const ROLE_CHECK: i32 = 1;

/// The actions of `menu`'s items (sections and submenus included) by
/// label, without the labels two different actions share.
pub(crate) fn label_actions(menu: &Menu) -> HashMap<String, String> {
    fn collect(menu: &Menu, out: &mut HashMap<String, Option<String>>) {
        for item in &menu.items {
            let label = item
                .attr("label")
                .and_then(|v| v.str())
                .map(|l| strip_mnemonic(&l));
            if let (Some(label), Some(action)) = (label, item.attr("action").and_then(|v| v.str()))
            {
                let slot = out.entry(label).or_insert_with(|| Some(action.clone()));
                if slot.as_deref() != Some(action.as_str()) {
                    *slot = None;
                }
            }
            for (_, sub) in &item.links {
                collect(sub, out);
            }
        }
    }
    let mut all = HashMap::new();
    collect(menu, &mut all);
    all.into_iter().filter_map(|(l, a)| Some((l, a?))).collect()
}

/// A label as a GtkModelButton shows it in its `text`: the mnemonic
/// underscores gone (`_Save` → `Save`, `__` → `_`).
pub(crate) fn strip_mnemonic(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut chars = label.chars();
    while let Some(c) = chars.next() {
        if c == '_' {
            match chars.next() {
                Some(n) => out.push(n),
                None => out.push('_'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// # Safety
/// `obj` is a live GObject.
pub(crate) unsafe fn has_prop(obj: gpointer, name: &str) -> bool {
    unsafe { !g_object_class_find_property(*(obj as *const gpointer), cs(name).as_ptr()).is_null() }
}

/// # Safety
/// `obj` is a live GObject with a boolean property `prop`.
pub(crate) unsafe fn get_bool(obj: gpointer, prop: &str) -> bool {
    let mut v: gboolean = 0;
    unsafe {
        g_object_get(
            obj,
            cs(prop).as_ptr(),
            &mut v as *mut gboolean,
            std::ptr::null::<i8>(),
        )
    };
    v != 0
}

unsafe fn get_int(obj: gpointer, prop: &str) -> i32 {
    let mut v: i32 = -1;
    unsafe {
        g_object_get(
            obj,
            cs(prop).as_ptr(),
            &mut v as *mut i32,
            std::ptr::null::<i8>(),
        )
    };
    v
}

/// # Safety
/// `obj` is a live GObject with a string property `prop`.
pub(crate) unsafe fn get_string(obj: gpointer, prop: &str) -> String {
    let mut p: *mut std::os::raw::c_char = std::ptr::null_mut();
    unsafe {
        g_object_get(
            obj,
            cs(prop).as_ptr(),
            &mut p as *mut *mut std::os::raw::c_char,
            std::ptr::null::<i8>(),
        );
        let s = cstr(p);
        g_free(p.cast());
        s
    }
}

unsafe fn is_model_button(w: gpointer) -> bool {
    unsafe { type_name(w) == "GtkModelButton" }
}

/// Whether the item `w` shows is enabled: a GtkModelButton follows its
/// action's enabled state with `sensitive`, or with `visible` for an item
/// with hidden-when="action-disabled".
///
/// # Safety
/// `w` is a live GtkWidget.
pub(crate) unsafe fn enabled(w: gpointer) -> bool {
    let g = gtk4();
    unsafe {
        (g.widget_get_sensitive)(w) != 0 && (!is_model_button(w) || (g.widget_get_visible)(w) != 0)
    }
}

/// The widgets for each action: the GtkModelButtons in `popovers` (each
/// as (source owner, popover, the model it shows)), and otherwise any
/// actionable widget of `window` with that action name (enabled state
/// only).
///
/// # Safety
/// `window` is a live GtkWindow, every popover a live GtkPopover.
pub(crate) unsafe fn read(window: gpointer, popovers: &[(gpointer, gpointer, &Menu)]) -> Buttons {
    let g = gtk4();
    let mut out = Buttons::default();
    unsafe {
        for (owner, popover, menu) in popovers {
            let actions = label_actions(menu);
            walk(*popover, &mut |w| {
                if !is_model_button(w) || !has_prop(w, "text") || !has_prop(w, "role") {
                    return;
                }
                let Some(action) = actions.get(&strip_mnemonic(&get_string(w, "text"))) else {
                    return;
                };
                let key = (*owner as usize, action.clone());
                if out.by_owner.contains_key(&key) {
                    return;
                }
                let toggle = (get_int(w, "role") == ROLE_CHECK).then(|| get_bool(w, "active"));
                out.by_owner.insert(
                    key,
                    Button {
                        widget: w,
                        enabled: enabled(w),
                        toggle,
                    },
                );
            });
        }
        let act_t = (g.actionable_get_type)();
        walk(window, &mut |w| {
            if g_type_check_instance_is_a(w, act_t) == 0 || is_model_button(w) {
                return;
            }
            let name = cstr((g.actionable_get_action_name)(w));
            if !name.is_empty() && !out.any.contains_key(&name) {
                out.any.insert(
                    name,
                    Button {
                        widget: w,
                        enabled: enabled(w),
                        toggle: None,
                    },
                );
            }
        });
    }
    out
}

#[cfg(test)]
#[path = "buttons_tests.rs"]
mod tests;
