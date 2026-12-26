//! Top-level labels (P2-3, F1), pure Rust: the app's display name for the
//! primary (hamburger) menu, the best a button offers for the others, and
//! none at all (the untitled mark) when it offers no real label: the
//! module never invents one.
#![deny(unsafe_code)]

/// What is known about the app, for the primary menu's label.
#[derive(Debug, Default, Clone)]
pub(crate) struct AppNames {
    /// `Name` of the application id's .desktop file.
    pub(crate) desktop_name: Option<String>,
    /// `g_get_application_name()`.
    pub(crate) application_name: Option<String>,
    /// `g_get_prgname()`.
    pub(crate) prgname: Option<String>,
    /// `g_application_get_application_id()`.
    pub(crate) app_id: Option<String>,
}

fn nonempty(s: &Option<String>) -> Option<&str> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

/// The app's display name: the .desktop Name; else an application name the
/// app set (GLib falls back to the prgname when it set none, so one equal
/// to the prgname does not count); else the application id's last
/// component, split at case changes (`org.gnome.TextEditor` → "Text
/// Editor"); else the prgname; else "Application".
pub(crate) fn app_label(names: &AppNames) -> String {
    if let Some(n) = nonempty(&names.desktop_name) {
        return n.to_string();
    }
    let prg = nonempty(&names.prgname);
    if let Some(n) = nonempty(&names.application_name)
        && Some(n) != prg
    {
        return n.to_string();
    }
    if let Some(n) = nonempty(&names.app_id).and_then(id_label) {
        return n;
    }
    prg.map_or_else(|| "Application".to_string(), str::to_string)
}

/// "Text Editor" from `org.gnome.TextEditor`, "Calculator" from
/// `org.gnome.Calculator`, "Foo bar" from `com.x.foo_bar`.
fn id_label(id: &str) -> Option<String> {
    let last = id.rsplit('.').next()?;
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in last.chars() {
        if c == '_' || c == '-' {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && prev_lower && !cur.is_empty() {
            words.push(std::mem::take(&mut cur));
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
        cur.push(c);
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    let joined = words.join(" ");
    let mut chars = joined.chars();
    let first = chars.next()?;
    Some(first.to_uppercase().chain(chars).collect())
}

/// Whether a menu button shows the HIG's main-menu icon
/// (`open-menu-symbolic`): the app's main menu when the app does not set
/// `primary` (Text Editor 50), but only for a button directly in a bar
/// (select::exported takes no other non-primary button), and only after a
/// `primary` one (app_role).
pub(crate) fn is_main_menu_icon(icon: &str) -> bool {
    icon.trim().strip_suffix("-symbolic").unwrap_or(icon.trim()) == "open-menu"
}

/// Which of the sources, given as (`primary`, is_main_menu_icon) in order,
/// takes the `app` role: the first `primary` one, else the first with the
/// main-menu icon, else none.
pub(crate) fn app_role(mains: &[(bool, bool)]) -> Option<usize> {
    mains
        .iter()
        .position(|m| m.0)
        .or_else(|| mains.iter().position(|m| m.1))
}

/// A menu button's real label (F1): its label, else its tooltip; None when
/// it has neither (exported with the untitled mark). The icon never makes
/// one.
pub(crate) fn button_label(label: &str, tooltip: &str) -> Option<String> {
    let clean = |s: &str| {
        let s = s.trim();
        (!s.is_empty()).then(|| s.to_string())
    };
    clean(label).or_else(|| clean(tooltip))
}

/// The label of a menu button (`own`: its label and tooltip), or of the
/// AdwSplitButton it is the dropdown of (`split`: the split button's label
/// and tooltip): then only the split button's count, never the dropdown's
/// own tooltip (libadwaita's default "More Options").
pub(crate) fn menu_button_label(own: (&str, &str), split: Option<(&str, &str)>) -> Option<String> {
    let (label, tooltip) = split.unwrap_or(own);
    button_label(label, tooltip)
}

/// Makes the labels unique ("More", "More 2"), in order; a menu without a
/// label stays without one (None: the untitled mark). Returns the labels.
pub(crate) fn finish(labels: Vec<Option<String>>) -> Vec<Option<String>> {
    let mut out: Vec<Option<String>> = Vec::with_capacity(labels.len());
    for l in labels {
        let Some(base) = l else {
            out.push(None);
            continue;
        };
        let mut label = base.clone();
        let mut n = 1;
        while out.iter().any(|o| o.as_deref() == Some(label.as_str())) {
            n += 1;
            label = format!("{base} {n}");
        }
        out.push(Some(label));
    }
    out
}

/// The indices of `items` to keep: the first of every run of equal ones
/// (`same(a, b)`), in order.
pub(crate) fn dedupe<T>(items: &[T], same: impl Fn(&T, &T) -> bool) -> Vec<usize> {
    let mut keep: Vec<usize> = Vec::new();
    for (i, it) in items.iter().enumerate() {
        if !keep.iter().any(|k| same(&items[*k], it)) {
            keep.push(i);
        }
    }
    keep
}

#[cfg(test)]
#[path = "labels_tests.rs"]
mod tests;
