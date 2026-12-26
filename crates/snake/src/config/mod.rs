pub(crate) mod borders;
pub(crate) mod accels;
pub(crate) mod app_name;
pub(crate) mod curated;
mod display_name;
mod format;
mod resolve;

#[cfg(test)]
pub use borders::resolve_border_config;
#[cfg(test)]
pub use resolve::resolve_config;

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
pub(crate) mod tests;
