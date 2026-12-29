// Links GLib, GObject and GIO, which GNOME Shell has. The shell's, Mutter's
// and Wayland's own functions are looked up at run time (src/ffi.rs).
fn main() {
    for lib in ["gio-2.0", "gobject-2.0", "glib-2.0"] {
        println!("cargo:rustc-link-lib=dylib={lib}");
    }
}
