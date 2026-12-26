// Links GLib, GObject and GIO, which every process that loads a GIO module
// already has. GTK is never linked: src/gtk.rs resolves it at run time, so
// the module stays inert in a process without GTK 4.
fn main() {
    for lib in ["gio-2.0", "gobject-2.0", "glib-2.0"] {
        println!("cargo:rustc-link-lib=dylib={lib}");
    }
}
