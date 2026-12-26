//! No code: this package holds the tests of `install/install.sh`, the one
//! installer for snake, the extension, the dock and menu bar programs, the
//! data snapshot and the Mac keys.
//! They run it under dash and bash against a copy of `install/` in a fake
//! checkout whose system paths point into a scratch root, with every
//! command that would act on the machine (sudo, systemctl, udevadm,
//! modprobe, gsettings, gnome-extensions, gjs, lsinitramfs,
//! update-initramfs) and every build tool (cargo, tsc,
//! glib-compile-schemas) replaced by stubs that record their calls. See
//! `tests/support/mod.rs`.
