//! Has the installed libadwaita say what it draws GNOME's apps in, as it is
//! set now: nothing else knows. It comes with all of GTK, which wants a main
//! loop and a connection to the display of its own and takes 80 MB, and it
//! only says what it was set to as it started. So a program of ours does not
//! load it: it starts itself once more, and that one asks, prints what it
//! hears ([`answer`]) and is gone, which takes a fifth of a second.
//!
//! Unsafe as what it calls is looked up by name as the program runs, so that
//! ours also start where there is no libadwaita.
#![allow(unsafe_code)]
use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::fmt::{Arguments, Write as _};
use std::io::{Read, Write as _};
use std::mem::{size_of, transmute_copy};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::ptr::null;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use super::adwaita::Colors;

/// What the one that asks is started with.
const ASK: &str = "--efnyui-colours";
/// It is given up on after this, as when the display does not answer.
const PATIENCE: Duration = Duration::from_secs(5);

/// The program answers, so it can be started to. One that does not would
/// start as a whole, and that one start another.
static ANSWERS: AtomicBool = AtomicBool::new(false);

/// Call it first of all. In the program that was started to ask, it answers
/// and ends that; in any other it only returns.
pub(super) fn answer() {
    ANSWERS.store(true, Ordering::Relaxed);
    if std::env::args_os().nth(1).is_none_or(|a| a != ASK) {
        return;
    }
    let (said, code) = match say() {
        Ok(colors) => (colors, 0),
        Err(why) => (format!("! {why}\n"), 1),
    };
    let _ = std::io::stdout().write_all(said.as_bytes());
    std::process::exit(code);
}

/// The colours, or None if there is no libadwaita or it does not say.
pub(super) fn ask(log: fn(Arguments<'_>)) -> Option<Colors> {
    if !ANSWERS.load(Ordering::Relaxed) {
        return None;
    }
    let mut command = Command::new("/proc/self/exe");
    command
        .arg(ASK)
        // Nobody is to read it out, and the shell's connection is not for it.
        .env("GTK_A11Y", "none")
        .env_remove("WAYLAND_SOCKET")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(name) = std::env::args_os().next() {
        command.arg0(name);
    }
    hear(command, PATIENCE).map_err(|why| log(format_args!("goes without the installed libadwaita's colours: {why}"))).ok()
}

/// What `command` says, which has to be within `patience`.
fn hear(mut command: Command, patience: Duration) -> Result<Colors, String> {
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let (tell, heard) = mpsc::channel();
    if let Some(mut out) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut said = String::new();
            let _ = out.read_to_string(&mut said);
            let _ = tell.send(said);
        });
    }
    let said = heard.recv_timeout(patience);
    if said.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let said = said.map_err(|_| "it does not answer".to_string())?;
    Colors::read(&said).ok_or_else(|| said.strip_prefix("! ").map_or("its answer is not whole", str::trim).to_string())
}

type Object = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct GdkRgba {
    parts: [f32; 4],
}

const RTLD_NOW: c_int = 2;

unsafe extern "C" {
    fn dlopen(file: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// libadwaita, with GTK, which it is linked to.
struct Library(*mut c_void);

impl Library {
    fn open() -> Result<Library, String> {
        // SAFETY: a name that ends in zero. What the library runs as it is
        // loaded is what it runs in every app.
        let handle = unsafe { dlopen(c"libadwaita-1.so.0".as_ptr(), RTLD_NOW) };
        if handle.is_null() { Err("it is not installed".into()) } else { Ok(Library(handle)) }
    }

    /// The function called `name`.
    ///
    /// # Safety
    /// `F` has to be its type.
    unsafe fn function<F: Copy>(&self, name: &CStr) -> Result<F, String> {
        const { assert!(size_of::<F>() == size_of::<*mut c_void>()) };
        // SAFETY: a handle that is never closed, and a name that ends in zero.
        let found = unsafe { dlsym(self.0, name.as_ptr()) };
        if found.is_null() {
            return Err(format!("it is too old: no {}", name.to_string_lossy()));
        }
        // SAFETY: as large as each other, and the caller vouches for the type.
        Ok(unsafe { transmute_copy(&found) })
    }
}

/// What a widget has that nothing gave a colour: no colour of a desktop's.
const NONE: [f32; 4] = [1.0 / 255.0, 2.0 / 255.0, 3.0 / 255.0, 1.0];

/// A class for each colour, which has it as the colour of its text: that is
/// what GTK works out and tells. What it cannot make sense of stays [`NONE`].
fn stylesheet() -> String {
    let mut css = String::from(".efnyui { color: rgb(1, 2, 3); }\n");
    for (name, color) in Colors::ASKED {
        let _ = writeln!(css, ".efnyui .efnyui-{name} {{ color: {color}; transition: none; }}");
    }
    css
}

fn hex(color: GdkRgba) -> String {
    // One that no screen has is the nearest that they do.
    color.parts.map(|p| format!("{:02x}", (p.clamp(0.0, 1.0) * 255.0).round() as u8)).concat()
}

/// Asks, and writes down what [`Colors::read`] reads. It opens no window.
fn say() -> Result<String, String> {
    let gtk = Library::open()?;
    // SAFETY: each is as GTK 4's and libadwaita's headers have it.
    unsafe {
        let init_check: unsafe extern "C" fn() -> c_int = gtk.function(c"gtk_init_check")?;
        let adw_init: unsafe extern "C" fn() = gtk.function(c"adw_init")?;
        let window_new: unsafe extern "C" fn() -> Object = gtk.function(c"gtk_window_new")?;
        let set_child: unsafe extern "C" fn(Object, Object) = gtk.function(c"gtk_window_set_child")?;
        let box_new: unsafe extern "C" fn(c_int, c_int) -> Object = gtk.function(c"gtk_box_new")?;
        let append: unsafe extern "C" fn(Object, Object) = gtk.function(c"gtk_box_append")?;
        let label_new: unsafe extern "C" fn(*const c_char) -> Object = gtk.function(c"gtk_label_new")?;
        let add_class: unsafe extern "C" fn(Object, *const c_char) = gtk.function(c"gtk_widget_add_css_class")?;
        let display: unsafe extern "C" fn(Object) -> Object = gtk.function(c"gtk_widget_get_display")?;
        let provider_new: unsafe extern "C" fn() -> Object = gtk.function(c"gtk_css_provider_new")?;
        let load: unsafe extern "C" fn(Object, *const c_char) = gtk.function(c"gtk_css_provider_load_from_string")?;
        let add_provider: unsafe extern "C" fn(Object, Object, c_uint) = gtk.function(c"gtk_style_context_add_provider_for_display")?;
        let color: unsafe extern "C" fn(Object, *mut GdkRgba) = gtk.function(c"gtk_widget_get_color")?;

        // All of it on this thread, which is the only one.
        if init_check() == 0 {
            return Err("there is no display".into());
        }
        adw_init();
        let (window, all, provider) = (window_new(), box_new(0, 0), provider_new());
        let css = CString::new(stylesheet()).map_err(|e| e.to_string())?;
        load(provider, css.as_ptr());
        // Over the user's own, which has 800: what ours ask for has theirs in it.
        add_provider(display(window), provider, 900);
        add_class(all, c"efnyui".as_ptr());
        set_child(window, all);

        let mut said = String::new();
        for (name, _) in Colors::ASKED {
            let label = label_new(null());
            let class = CString::new(format!("efnyui-{name}")).map_err(|e| e.to_string())?;
            add_class(label, class.as_ptr());
            append(all, label);
            let mut is = GdkRgba::default();
            color(label, &raw mut is);
            if is.parts.iter().zip(NONE).all(|(a, b)| (a - b).abs() < 0.001) {
                return Err(format!("it is too old: no colour for {name}"));
            }
            let _ = writeln!(said, "{name} {}", hex(is));
        }
        Ok(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]).stdout(Stdio::piped());
        command
    }

    #[test]
    fn a_program_that_does_not_answer_is_not_started_again() {
        // This one does not call `answer`, and would run all the tests.
        assert_eq!(ask(|_| panic!("it tried")), None);
    }

    #[test]
    fn says_why_there_are_no_colours() {
        let why = |script| hear(sh(script), PATIENCE).unwrap_err();
        assert_eq!(why("echo '! there is no display'; exit 1"), "there is no display");
        assert_eq!(why("echo window 000000ff"), "its answer is not whole");
        assert_eq!(why("kill -9 $$"), "its answer is not whole");
        assert!(hear(Command::new("/nonexistent"), PATIENCE).is_err());
    }

    #[test]
    fn one_that_hangs_is_given_up_on() {
        let began = std::time::Instant::now();
        assert_eq!(hear(sh("exec sleep 30"), Duration::from_millis(50)).unwrap_err(), "it does not answer");
        assert!(began.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn colours_no_screen_has_are_the_nearest() {
        assert_eq!(hex(GdkRgba { parts: [1.2, -0.1, 0.5, 0.35] }), "ff008059");
    }
}
