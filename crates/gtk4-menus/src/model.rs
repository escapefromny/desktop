//! A snapshot of a GMenuModel (items, attributes, linked sections and
//! submenus) and the GMenu built back from it with the actions rewritten.
//! Needs GIO only, no GTK. Snapshots compare structurally (attributes and
//! links in name order, values by `g_variant_equal`), which is what the
//! duplicate check of source models uses.

use std::os::raw::c_char;

use crate::ffi::*;
use crate::glib::{Obj, Variant, cs, cstr};

/// Deepest nesting copied; a deeper (or cyclic) model is cut there.
pub(crate) const MAX_DEPTH: usize = 16;

/// GTK's placeholder attribute for a custom widget in a popover
/// (`gtk_popover_menu_add_child`); such an item has no meaning outside the
/// popover and is not copied.
const CUSTOM: &str = "custom";

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Menu {
    pub(crate) items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Item {
    /// Sorted by name.
    pub(crate) attrs: Vec<(String, Variant)>,
    /// Sorted by name (`section`, `submenu`, ...).
    pub(crate) links: Vec<(String, Menu)>,
}

impl Item {
    pub(crate) fn attr(&self, name: &str) -> Option<&Variant> {
        self.attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }
}

impl Menu {
    /// Items with an action, at any depth.
    pub(crate) fn action_count(&self) -> usize {
        self.items
            .iter()
            .map(|i| {
                usize::from(i.attr("action").is_some())
                    + i.links.iter().map(|(_, m)| m.action_count()).sum::<usize>()
            })
            .sum()
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Whether a copy would show anything: an item that is not a custom
    /// widget placeholder.
    pub(crate) fn copyable(&self) -> bool {
        self.items.iter().any(|i| i.attr(CUSTOM).is_none())
    }
}

/// Snapshots `model`; every model met (itself and every linked one) is
/// pushed to `models`, for watching their `items-changed`.
///
/// # Safety
/// `model` is a live GMenuModel.
pub(crate) unsafe fn read(model: Ptr, models: &mut Vec<Ptr>) -> Menu {
    unsafe { read_at(model, &mut Vec::new(), models) }
}

/// `path`: the models above this one (a model linking to an ancestor is a
/// cycle and is cut).
unsafe fn read_at(model: Ptr, path: &mut Vec<Ptr>, models: &mut Vec<Ptr>) -> Menu {
    let mut menu = Menu::default();
    if path.len() >= MAX_DEPTH || path.contains(&model) {
        return menu;
    }
    if !models.contains(&model) {
        models.push(model);
    }
    path.push(model);
    let (mut name, mut v, mut sub): (*const c_char, Ptr, Ptr) =
        (std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut());
    unsafe {
        for i in 0..g_menu_model_get_n_items(model).max(0) {
            let mut item = Item::default();
            let it = Obj::take(g_menu_model_iterate_item_attributes(model, i));
            while let Some(it) = &it {
                if g_menu_attribute_iter_get_next(it.ptr(), &mut name, &mut v) == 0 {
                    break;
                }
                if let Some(v) = Variant::take(v) {
                    item.attrs.push((cstr(name), v));
                }
            }
            let it = Obj::take(g_menu_model_iterate_item_links(model, i));
            while let Some(it) = &it {
                if g_menu_link_iter_get_next(it.ptr(), &mut name, &mut sub) == 0 {
                    break;
                }
                if let Some(sub) = Obj::take(sub) {
                    item.links
                        .push((cstr(name), read_at(sub.ptr(), path, models)));
                }
            }
            item.attrs.sort_by(|a, b| a.0.cmp(&b.0));
            item.links.sort_by(|a, b| a.0.cmp(&b.0));
            menu.items.push(item);
        }
    }
    path.pop();
    menu
}

/// How an action name is rewritten: given the action and the type string
/// of the item's target (if any), the name the copy uses, or None to drop
/// the action from the item.
pub(crate) type Rewrite<'a> = dyn FnMut(&str, Option<&str>) -> Option<String> + 'a;

/// A new GMenu with `menu`'s items, `custom` items left out, every
/// `action` passed through `rewrite`.
pub(crate) fn build(menu: &Menu, rewrite: &mut Rewrite<'_>) -> Obj {
    unsafe {
        let dst = Obj::take(g_menu_new()).expect("g_menu_new");
        for item in &menu.items {
            if item.attr(CUSTOM).is_some() {
                continue;
            }
            let it = Obj::take(g_menu_item_new(std::ptr::null(), std::ptr::null()))
                .expect("g_menu_item_new");
            build_item(it.ptr(), item, rewrite);
            g_menu_append_item(dst.ptr(), it.ptr());
        }
        dst
    }
}

unsafe fn build_item(it: Ptr, item: &Item, rewrite: &mut Rewrite<'_>) {
    let target_type = item.attr("target").map(Variant::type_string);
    unsafe {
        for (name, v) in &item.attrs {
            if name == "action" {
                let Some(action) = v.str() else { continue };
                if let Some(new) = rewrite(&action, target_type.as_deref()) {
                    g_menu_item_set_attribute_value(
                        it,
                        cs(name).as_ptr(),
                        Variant::string(&new).ptr(),
                    );
                }
            } else {
                g_menu_item_set_attribute_value(it, cs(name).as_ptr(), v.ptr());
            }
        }
        for (name, sub) in &item.links {
            let copy = build(sub, rewrite);
            g_menu_item_set_link(it, cs(name).as_ptr(), copy.ptr());
        }
    }
}

/// A top-level menubar item: `label` (None: no label attribute at all),
/// the copied `submenu`, and the extra string attributes (the provenance
/// and role markers).
pub(crate) fn top_item(label: Option<&str>, submenu: &Obj, attrs: &[(&str, String)]) -> Obj {
    unsafe {
        let label = label.map(cs);
        let label_ptr = label.as_ref().map_or(std::ptr::null(), |l| l.as_ptr());
        let it = Obj::take(g_menu_item_new(label_ptr, std::ptr::null())).expect("g_menu_item_new");
        g_menu_item_set_link(it.ptr(), cs("submenu").as_ptr(), submenu.ptr());
        for (name, value) in attrs {
            g_menu_item_set_attribute_value(
                it.ptr(),
                cs(name).as_ptr(),
                Variant::string(value).ptr(),
            );
        }
        it
    }
}

#[cfg(test)]
#[path = "model_tests/mod.rs"]
mod tests;
