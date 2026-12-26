//! One line on stderr, which is the journal when something else runs us.

#[allow(clippy::print_stderr)]
pub fn line(message: impl std::fmt::Display) {
    eprintln!("[efny-menubar] {message}");
}
