//! The app name snake sends on FocusChanged (B1-15): `names.json` (the
//! user's, then the shipped one), else the app's `.desktop` Name localized
//! as GLib reads it, else from the app id.

mod bus_support;
mod fake_app;

use std::path::Path;

use bus_support::*;
use fake_app::client::*;

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn name_of(c: &Client, app_id: &str) -> String {
    let reply = c.focus(&Window {
        app_id,
        ..Window::default()
    });
    reply["app_name"].as_str().unwrap().to_string()
}

#[test]
fn focus_names_the_app_from_names_json_then_its_desktop_file_then_its_id() {
    let bus = Bus::new("appname");
    let share = bus.home().join("share");
    let apps = share.join("applications");
    let files = "[Desktop Entry]\nType=Application\nName=Files\nName[de]=Dateien\n";
    write(&apps.join("org.example.Files.desktop"), files);
    write(
        &apps.join("org.example.Hidden.desktop"),
        "[Desktop Entry]\nType=Application\nName=Shown If Not Hidden\nHidden=true\n",
    );
    write(
        &apps.join("org.example.Renamed.desktop"),
        "[Desktop Entry]\nType=Application\nName=From Desktop\n",
    );
    write(
        &apps.join("vendor/nested.desktop"),
        "[Desktop Entry]\nType=Application\nName=Nested App\n",
    );
    // The user's data directory is searched before XDG_DATA_DIRS.
    let user_apps = bus.home().join(".local/share/applications");
    write(
        &user_apps.join("org.example.Mine.desktop"),
        "[Desktop Entry]\nType=Application\nName=User Copy\n",
    );
    write(
        &apps.join("org.example.Mine.desktop"),
        "[Desktop Entry]\nType=Application\nName=System Copy\n",
    );
    let shipped = bus.home().join("shipped");
    write(
        &shipped.join("names.json"),
        r#"{"org.example.Renamed": "Shipped Name", "org.example.Mine": "Shipped Mine"}"#,
    );
    write(
        &bus.home().join(".config/escapefromny/menus/names.json"),
        r#"{"org.example.Mine": "User Name"}"#,
    );

    let _snake = bus.snake_with(&[
        ("XDG_DATA_DIRS", share.to_str().unwrap()),
        ("SNAKE_SHIPPED_MENUS_DIR", shipped.to_str().unwrap()),
        ("LANG", "de_DE.UTF-8"),
    ]);
    bus.wait_owned(SNAKE);
    let c = Client {
        conn: bus.connect(),
    };

    assert_eq!(
        name_of(&c, "org.example.Files"),
        "Dateien",
        "the desktop Name, localized"
    );
    assert_eq!(
        name_of(&c, "org.example.Renamed"),
        "Shipped Name",
        "shipped names.json beats the desktop file"
    );
    assert_eq!(
        name_of(&c, "org.example.Mine"),
        "User Name",
        "the user's names.json beats the shipped one"
    );
    assert_eq!(
        name_of(&c, "org.example.Hidden"),
        "Hidden",
        "a Hidden entry is no app: from the id"
    );
    assert_eq!(
        name_of(&c, "vendor-nested"),
        "Nested App",
        "the subdirectory prefix rule"
    );
    assert_eq!(
        name_of(&c, "org.example.Unknown"),
        "Unknown",
        "no desktop file: from the id"
    );
}

#[test]
fn the_user_data_directory_wins_and_the_c_locale_reads_the_plain_name() {
    let bus = Bus::new("appname-user");
    let share = bus.home().join("share");
    write(
        &share.join("applications/org.example.Mine.desktop"),
        "[Desktop Entry]\nType=Application\nName=System Copy\n",
    );
    let user = bus
        .home()
        .join(".local/share/applications/org.example.Mine.desktop");
    write(
        &user,
        "[Desktop Entry]\nType=Application\nName=User Copy\nName[de]=Benutzer\n",
    );
    let empty = bus.home().join("no-shipped");
    let _snake = bus.snake_with(&[
        ("XDG_DATA_DIRS", share.to_str().unwrap()),
        ("SNAKE_SHIPPED_MENUS_DIR", empty.to_str().unwrap()),
    ]);
    bus.wait_owned(SNAKE);
    let c = Client {
        conn: bus.connect(),
    };
    assert_eq!(name_of(&c, "org.example.Mine"), "User Copy");
}
