//! Folder stack path normalization, display naming, and validation helpers.

use std::path::Path;
use std::process::Command;

use crate::gsettings::FolderStack;

/// Formats a folder stack path into `(title, subtitle)`.
pub fn stack_display_name(path: &str) -> (String, String) {
    if path == "xdg:download" {
        return ("Downloads".to_owned(), "xdg:download".to_owned());
    }
    let title = Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or(path)
        .to_owned();
    (title, path.to_owned())
}

/// Validates and normalizes a folder path (`xdg:download`, `~/...`, or absolute directory).
pub fn validate_folder_path(raw: &str, existing: &[FolderStack]) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Enter a folder path or xdg:download.".to_owned());
    }
    let normalized = if trimmed == "xdg:download" {
        "xdg:download".to_owned()
    } else if let Some(rest) = trimmed.strip_prefix("~/") {
        let Some(home) = std::env::var_os("HOME") else {
            return Err("Could not expand ~: HOME is not set.".to_owned());
        };
        Path::new(&home).join(rest).to_string_lossy().into_owned()
    } else if trimmed == "~" {
        let Some(home) = std::env::var_os("HOME") else {
            return Err("Could not expand ~: HOME is not set.".to_owned());
        };
        Path::new(&home).to_string_lossy().into_owned()
    } else if trimmed.starts_with('/') {
        trimmed.trim_end_matches('/').to_owned()
    } else {
        return Err("Use an absolute path (starting with /) or xdg:download.".to_owned());
    };
    let normalized = if normalized.is_empty() {
        "/".to_owned()
    } else {
        normalized
    };

    if normalized != "xdg:download" && !Path::new(&normalized).is_dir() {
        return Err(format!("Folder does not exist: {normalized}"));
    }
    if existing.iter().any(|st| st.path == normalized) {
        return Err("That folder is already in Dock stacks.".to_owned());
    }
    Ok(normalized)
}

/// Spawns `zenity` (or `kdialog` fallback) to pick a directory interactively.
pub fn run_folder_picker() -> Option<String> {
    if let Ok(out) = Command::new("zenity")
        .args([
            "--file-selection",
            "--directory",
            "--title=Select Folder Stack",
        ])
        .output()
        && out.status.success()
    {
        let p = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if !p.is_empty() {
            return Some(p);
        }
    }
    if let Ok(out) = Command::new("kdialog")
        .args(["--getexistingdirectory"])
        .output()
        && out.status.success()
    {
        let p = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if !p.is_empty() {
            return Some(p);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stack_display_handles_xdg_and_paths() {
        assert_eq!(
            stack_display_name("xdg:download"),
            ("Downloads".into(), "xdg:download".into())
        );
        assert_eq!(
            stack_display_name("/home/alice/Projects"),
            ("Projects".into(), "/home/alice/Projects".into())
        );
    }

    #[test]
    fn validate_folder_path_accepts_xdg_and_rejects_duplicates() {
        let existing = vec![FolderStack::downloads_default()];
        assert!(validate_folder_path("xdg:download", &existing).is_err());
        assert_eq!(
            validate_folder_path("xdg:download", &[]),
            Ok("xdg:download".into())
        );
        assert!(validate_folder_path("relative/path", &[]).is_err());
        assert!(validate_folder_path("", &[]).is_err());
        assert!(validate_folder_path("/definitely/nonexistent/efny-test-dir", &[]).is_err());
        assert_eq!(validate_folder_path("/tmp/", &[]), Ok("/tmp".into()));
    }
}
