//! B1-11 on the installed apps with the shipped accelerator tables (the
//! configs repo's `accels/`, $EFNY_CONFIGS_DIR else `configs` beside this
//! repository): the frame snake builds from Files' and Text Editor's own
//! binaries. Runs only while the installed binary is the build its table
//! was read from; otherwise (another build, or the app not installed) it
//! says so and skips, as a stale build-id gives no table keys anyway.
//! Reads files only: nothing is launched and no bus is used. The window's
//! AT-SPI actions are the lists read headless from these apps
//! (`nautilus::LIVE`, `TEXT_EDITOR_FRAME`), as on focus.

use serde_json::Value;

use super::b1_11::{app_menu, shape};
use super::names;
use super::nautilus::LIVE;
use crate::config::accels::{find, AccelDirs, Build};
use crate::config::tests::configs_dir;
use crate::harvest::{harvest_app, HarvestEnv};
use crate::layout::tests::fixtures::TEXT_EDITOR_FRAME;
use crate::resolve::dump::to_json;
use crate::resolve::harvested::Harvested;

/// The app's frame JSON (step 4, with `live` as the window's AT-SPI
/// actions) and its table entry, or None when the installed build has
/// none in the shipped tables.
fn installed(app_id: &str, live: &[&str]) -> Option<(Value, Build)> {
    let env = HarvestEnv {
        cache_dir: None,
        ..HarvestEnv::from_env()
    };
    let h = match harvest_app(app_id, &env) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("skipped: {app_id}: {e}");
            return None;
        }
    };
    let build_id = h.draft.identity.build_id.as_deref();
    let dirs = AccelDirs {
        user: None,
        shipped: Some(configs_dir().join("accels")),
    };
    let found = find(app_id, build_id, &dirs);
    assert!(found.errors.is_empty(), "{:?}", found.errors);
    let Some((_, build)) = found.table else {
        eprintln!(
            "skipped: {app_id}: the shipped table has no entry for the installed build ({})",
            found.describe(build_id)
        );
        return None;
    };
    let name = h.desktop.name.clone().unwrap();
    let harvested = Harvested::with_keys(&h.draft, Some(app_id), Some(&build));
    Some((to_json(&name, &harvested, Some(&names(live))), build))
}

fn menu(frame: &Value, key: &str) -> Vec<Value> {
    let m = frame["menus"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["key"] == key);
    m.unwrap_or_else(|| panic!("no {key} menu")).clone()["items"]
        .as_array()
        .unwrap()
        .clone()
}

fn item<'a>(items: &'a [Value], label: &str) -> &'a Value {
    items
        .iter()
        .find(|i| i["label"] == label)
        .unwrap_or_else(|| panic!("no {label} in {:?}", shape(items)))
}

#[test]
fn installed_files_shows_its_runtime_keys_from_the_shipped_table() {
    let Some((frame, build)) = installed("org.gnome.Nautilus", LIVE) else {
        return;
    };
    assert!(
        build.tool.starts_with("snake probe-accels "),
        "{}",
        build.tool
    );
    assert_eq!(
        shape(&menu(&frame, "app")),
        app_menu(&["About Files", "Preferences [<Primary>comma]"])
    );
    let file = menu(&frame, "file");
    let close = item(&file, "Close Window");
    assert_eq!(close["accel"], "<Primary>w");
    assert_eq!(
        close["action"], "win.close-current-view",
        "the app's own close runs it"
    );
    let edit = menu(&frame, "edit");
    assert_eq!(item(&edit, "Undo")["accel"], "<Primary>z");
    assert_eq!(item(&edit, "Redo")["accel"], "<Primary><Shift>z");
}

#[test]
fn installed_text_editor_shows_preferences_and_the_app_menu_tail() {
    let Some((frame, build)) = installed("org.gnome.TextEditor", TEXT_EDITOR_FRAME) else {
        return;
    };
    // Read, and it sets no key at runtime: its keys are its files'.
    assert!(build.accels.is_empty(), "{:?}", build.accels);
    assert_eq!(
        shape(&menu(&frame, "app")),
        app_menu(&["About Text Editor", "Preferences [<Primary>comma]"])
    );
}
