//! The app's files: its id, object path, command line and dialog.

use super::super::source::{app_id_is_valid, dialog_of, launch_argv, object_path};
use crate::harvest::model::{Provenance, ResourceOrigin};
use crate::harvest::scan::UiDoc;

#[test]
fn the_object_path_is_the_app_id_with_slashes() {
    assert_eq!(object_path("org.gnome.Nautilus"), "/org/gnome/Nautilus");
    assert_eq!(object_path("org.example.my-app"), "/org/example/my_app");
    assert_eq!(object_path("io.github.x_y.App"), "/io/github/x_y/App");
}

#[test]
fn app_ids_are_checked_as_gapplication_does() {
    for ok in [
        "org.gnome.Nautilus",
        "org.example.my-app",
        "a.b",
        "io.github.x_y.App2",
    ] {
        assert!(app_id_is_valid(ok), "{ok}");
    }
    for bad in [
        "",
        "nautilus",
        "org..x",
        ".org.x",
        "org.x.",
        "org.1x",
        "org/x.y",
        "org.x y",
        "../x.y",
        "org.x.y.desktop/",
    ] {
        assert!(!app_id_is_valid(bad), "{bad}");
    }
    assert!(!app_id_is_valid(&format!("org.{}", "a".repeat(260))));
}

#[test]
fn the_launch_runs_the_binary_with_execs_arguments_but_no_field_codes() {
    let bin = "/usr/bin/app";
    let argv = |exec: Option<&str>| launch_argv(exec, bin);
    assert_eq!(argv(Some("app --new-window %U")), [bin, "--new-window"]);
    assert_eq!(argv(Some("app %F")), [bin]);
    assert_eq!(
        argv(Some("/opt/app/bin/app --x=%% %f %i %c %k")),
        [bin, "--x=%"]
    );
    assert_eq!(argv(Some("env FOO=1 app --flag %u")), [bin, "--flag"]);
    assert_eq!(argv(Some("\"app\" \"two words\"")), [bin, "two words"]);
    // Unreadable Exec, or none: the binary alone.
    assert_eq!(argv(Some("app \"unterminated")), [bin]);
    assert_eq!(argv(Some("sh -c app")), [bin]);
    assert_eq!(argv(None), [bin]);
}

fn doc(resource: &str, text: &str) -> UiDoc {
    UiDoc {
        provenance: Provenance {
            file: "/usr/bin/app".into(),
            origin: ResourceOrigin::ElfSection {
                section: ".gresource.app".into(),
                resource: resource.into(),
            },
        },
        text: text.into(),
    }
}

const DIALOG: &str = r#"<interface><object class="AdwShortcutsDialog"><child><object class="AdwShortcutsSection"><property name="title">General</property><child><object class="AdwShortcutsItem"><property name="title">Quit</property><property name="action-name">app.quit</property></object></child></object></child></object></interface>"#;
const OTHER: &str = r#"<interface><object class="AdwShortcutsDialog"><child><object class="AdwShortcutsSection"><child><object class="AdwShortcutsItem"><property name="title">Other</property></object></child></object></child></object></interface>"#;
const WINDOW: &str =
    r#"<interface><template class="AppWindow" parent="AdwApplicationWindow"/></interface>"#;

#[test]
fn the_dialog_is_the_adw_shortcuts_dialog_adwapplication_opens() {
    let docs = [
        doc("/org/example/app/window.ui", WINDOW),
        doc("/org/example/app/shortcuts-dialog.ui", DIALOG),
    ];
    let (resource, sections) = dialog_of("org.example.App", &docs).unwrap();
    assert_eq!(resource, "/org/example/app/shortcuts-dialog.ui");
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0].title.as_deref(), Some("General"));
    assert_eq!(
        sections[0].items[0].action_name.as_deref(),
        Some("app.quit")
    );
}

#[test]
fn with_several_dialogs_only_the_one_at_the_app_ids_base_is_taken() {
    let docs = [
        doc("/org/example/lib/shortcuts-dialog.ui", OTHER),
        doc("/org/example/App/shortcuts-dialog.ui", DIALOG),
    ];
    let (resource, _) = dialog_of("org.example.App", &docs).unwrap();
    assert_eq!(resource, "/org/example/App/shortcuts-dialog.ui");
    let none = [
        doc("/org/a/shortcuts-dialog.ui", OTHER),
        doc("/org/b/shortcuts-dialog.ui", DIALOG),
    ];
    let e = dialog_of("org.example.App", &none).unwrap_err();
    assert!(
        e.contains("2 shortcuts dialogs, none at /org/example/App"),
        "{e}"
    );
}

#[test]
fn no_dialog_is_an_error() {
    // Not named shortcuts-dialog.ui, or not an AdwShortcutsDialog.
    let docs = [
        doc("/org/example/app/help.ui", DIALOG),
        doc("/org/example/app/shortcuts-dialog.ui", WINDOW),
    ];
    let e = dialog_of("org.example.App", &docs).unwrap_err();
    assert!(e.contains("no AdwShortcutsDialog"), "{e}");
    let e = dialog_of("org.example.App", &[]).unwrap_err();
    assert!(e.contains("carries no .ui documents"), "{e}");
}
