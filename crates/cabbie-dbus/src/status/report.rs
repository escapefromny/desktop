//! The context report (keys.md, Lifecycle and Actions): what the
//! diagnostics double tap shows, `cabbie context` prints, `type_context`
//! types and `log_context` logs. It names the window, the device and how
//! cabbie reads it, and never any key data.

use std::fmt;

use super::{DeviceStatus, Status};

/// The report for one moment: the focused window and, when the report is
/// about a key press, the device it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    fields: Vec<(&'static str, String)>,
}

impl Report {
    /// The report for `status`. `device` is the device the triggering key
    /// came from, or `None` when there is none (`cabbie context`).
    pub fn new(status: &Status, device: Option<&DeviceStatus>) -> Report {
        let e = &status.engine;
        let list = |items: &[String]| {
            if items.is_empty() {
                "none".to_owned()
            } else {
                items.join(", ")
            }
        };
        let (device, kbtype) = match device {
            Some(d) => (d.name.clone(), d.kbtype.map_or("none", |k| k.name())),
            None => ("none".to_owned(), "none"),
        };
        let fields = vec![
            ("wm_class", e.focus.wm_class.clone()),
            ("app_id", e.focus.app_id.clone()),
            ("title", e.focus.title.clone()),
            ("device", device),
            ("kbtype", kbtype.to_owned()),
            ("context", e.context.name().to_owned()),
            ("groups", list(&e.groups)),
            ("keymaps", list(&e.active_keymaps)),
        ];
        Report { fields }
    }

    /// `(label, value)` pairs, in display order.
    pub fn fields(&self) -> &[(&'static str, String)] {
        &self.fields
    }

    /// The report on one line, for the log: `label=value` pairs separated
    /// by spaces, every value quoted and escaped so a title with spaces or
    /// newlines stays on the line and unambiguous.
    pub fn one_line(&self) -> String {
        self.fields
            .iter()
            .map(|(label, value)| format!("{label}={value:?}"))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

impl fmt::Display for Report {
    /// One `label: value` line per field, for a notification body or a
    /// terminal.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, (label, value)) in self.fields.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            write!(f, "{label}: {value}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use cabbie_config::{Context, Focus, KbType};

    use super::*;
    use crate::status::{DeviceClass, EngineStatus};

    fn status() -> Status {
        let engine = EngineStatus {
            context: Context::Terminal,
            focus: Focus {
                app_id: "org.gnome.Ptyxis".into(),
                wm_class: "ptyxis".into(),
                title: "tester@host: ~".into(),
            },
            groups: vec!["terminals".into(), "gtk".into()],
            active_keymaps: vec!["terminal".into(), "globals".into()],
            ..EngineStatus::default()
        };
        Status::new(engine, None)
    }

    fn keyboard() -> DeviceStatus {
        DeviceStatus {
            name: "Apple Magic Keyboard".into(),
            class: DeviceClass::Keyboard,
            kbtype: Some(KbType::Apple),
            grabbed: true,
            id: "bt-004c-0267".into(),
        }
    }

    #[test]
    fn multi_line_report() {
        let report = Report::new(&status(), Some(&keyboard()));
        assert_eq!(
            report.to_string(),
            "wm_class: ptyxis\n\
             app_id: org.gnome.Ptyxis\n\
             title: tester@host: ~\n\
             device: Apple Magic Keyboard\n\
             kbtype: apple\n\
             context: terminal\n\
             groups: terminals, gtk\n\
             keymaps: terminal, globals"
        );
    }

    #[test]
    fn one_line_report_quotes_every_value() {
        let mut s = status();
        s.engine.focus.title = "two\nlines \"quoted\"".into();
        let line = Report::new(&s, Some(&keyboard())).one_line();
        assert!(!line.contains('\n'), "{line}");
        assert!(line.starts_with("wm_class=\"ptyxis\" app_id=\"org.gnome.Ptyxis\" "));
        assert!(line.contains(r#"title="two\nlines \"quoted\"""#), "{line}");
        assert!(line.ends_with(r#"groups="terminals, gtk" keymaps="terminal, globals""#));
    }

    #[test]
    fn without_a_device_or_focus() {
        let report = Report::new(&Status::new(EngineStatus::default(), None), None);
        let fields: Vec<_> = report
            .fields()
            .iter()
            .map(|(l, v)| (*l, v.as_str()))
            .collect();
        assert_eq!(
            fields,
            [
                ("wm_class", ""),
                ("app_id", ""),
                ("title", ""),
                ("device", "none"),
                ("kbtype", "none"),
                ("context", "gui"),
                ("groups", "none"),
                ("keymaps", "none"),
            ]
        );
    }

    #[test]
    fn a_device_that_is_not_a_keyboard_has_no_kbtype() {
        let mouse = DeviceStatus {
            kbtype: None,
            class: DeviceClass::Pointer,
            ..keyboard()
        };
        let report = Report::new(&status(), Some(&mouse));
        assert!(report.to_string().contains("kbtype: none"));
    }
}
