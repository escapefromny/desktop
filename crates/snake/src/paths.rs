/// Base config directory for escapefromny.
pub(crate) const CONFIG_BASE: &str = ".config/escapefromny";

/// Resolve the base config directory (~/.config/escapefromny/).
pub(crate) fn config_base_dir() -> Option<std::path::PathBuf> {
    std::env::var("HOME").ok().map(|h| std::path::PathBuf::from(h).join(CONFIG_BASE))
}

/// Resolve the menus config directory (~/.config/escapefromny/menus/).
pub(crate) fn config_menus_dir() -> Option<std::path::PathBuf> {
    config_base_dir().map(|d| d.join("menus"))
}

/// Resolve the borders config directory (~/.config/escapefromny/borders/).
pub(crate) fn config_borders_dir() -> Option<std::path::PathBuf> {
    config_base_dir().map(|d| d.join("borders"))
}
