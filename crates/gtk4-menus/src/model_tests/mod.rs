//! GMenu fixtures: GIO only, no GTK.
use super::*;
use crate::actions;

fn menu() -> Obj {
    unsafe { Obj::take(g_menu_new()).unwrap() }
}

fn item(label: Option<&str>, action: Option<&str>) -> Obj {
    let l = label.map(cs);
    let a = action.map(cs);
    unsafe {
        Obj::take(g_menu_item_new(
            l.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
            a.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
        ))
        .unwrap()
    }
}

fn set(it: &Obj, name: &str, v: &Variant) {
    unsafe { g_menu_item_set_attribute_value(it.ptr(), cs(name).as_ptr(), v.ptr()) }
}

fn link(it: &Obj, name: &str, m: &Obj) {
    unsafe { g_menu_item_set_link(it.ptr(), cs(name).as_ptr(), m.ptr()) }
}

fn append(m: &Obj, it: &Obj) {
    unsafe { g_menu_append_item(m.ptr(), it.ptr()) }
}

fn int32(i: i32) -> Variant {
    unsafe extern "C" {
        fn g_variant_new_int32(i: i32) -> Ptr;
    }
    unsafe { Variant::take(g_variant_ref_sink(g_variant_new_int32(i))).unwrap() }
}

/// About (app.about), a section with a check item and a radio pair
/// (`target`), a submenu, and a custom-widget placeholder.
fn fixture(attr_order_flipped: bool) -> Obj {
    let m = menu();
    append(&m, &item(Some("_About"), Some("app.about")));
    let section = menu();
    let check = item(
        Some("Case Sensitive"),
        Some("search-options.case-sensitive"),
    );
    append(&section, &check);
    for mode in ["basic", "advanced"] {
        let r = item(None, None);
        let (a, b) = (
            ("label", Variant::string(mode)),
            ("target", Variant::string(mode)),
        );
        let pairs = if attr_order_flipped { [b, a] } else { [a, b] };
        for (n, v) in &pairs {
            set(&r, n, v);
        }
        set(&r, "action", &Variant::string("win.mode"));
        append(&section, &r);
    }
    let s = item(Some("Options"), None);
    link(&s, "section", &section);
    append(&m, &s);
    let sub = menu();
    append(&sub, &item(Some("Zoom In"), Some("page.zoom-in")));
    let it = item(Some("View"), None);
    link(&it, "submenu", &sub);
    append(&m, &it);
    let custom = item(None, None);
    set(&custom, "custom", &Variant::string("zoom"));
    append(&m, &custom);
    m
}

fn snap(m: &Obj) -> Menu {
    unsafe { read(m.ptr(), &mut Vec::new()) }
}

fn label(it: &Item) -> Option<String> {
    it.attr("label").and_then(Variant::str)
}

mod copy;
mod shape;
