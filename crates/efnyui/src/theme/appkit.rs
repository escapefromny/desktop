//! Asks AppKit how macOS looks, and hears when that changes. All of it is on
//! the main thread, which is where gpui runs.
//!
//! Unsafe where AppKit's names are read and where it is told whom to call.
#![allow(unsafe_code)]
use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::null_mut;

use async_channel::{Receiver, Sender};
use block2::StackBlock;
use gpui::Rgba;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSColor, NSColorSpace, NSSystemColorsDidChangeNotification};
use objc2_foundation::{ns_string, NSArray, NSKeyValueObservingOptions, NSNotification, NSNotificationCenter, NSObject, NSObjectNSKeyValueObserverRegistration, NSString};

use super::mac::Colors;
use super::{Own, Scheme, System};

/// `color` as it is now. None for one that is a pattern.
fn plain(color: &NSColor) -> Option<Rgba> {
    let c = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    let [r, g, b, a] = [c.redComponent(), c.greenComponent(), c.blueComponent(), c.alphaComponent()].map(|part| part as f32);
    Some(Rgba { r, g, b, a })
}

fn colors() -> Option<Colors> {
    Some(Colors {
        window_background: plain(&NSColor::windowBackgroundColor())?,
        separator: plain(&NSColor::separatorColor())?,
        label: plain(&NSColor::labelColor())?,
        secondary_label: plain(&NSColor::secondaryLabelColor())?,
        tertiary_label: plain(&NSColor::tertiaryLabelColor())?,
        selected_content_background: plain(&NSColor::selectedContentBackgroundColor())?,
        selected_menu_item_text: plain(&NSColor::selectedMenuItemTextColor())?,
        link: plain(&NSColor::linkColor())?,
        text_background: plain(&NSColor::textBackgroundColor())?,
        system_red: plain(&NSColor::systemRedColor())?,
        system_green: plain(&NSColor::systemGreenColor())?,
        system_orange: plain(&NSColor::systemOrangeColor())?,
    })
}

/// How the program is to look now.
pub fn ask(main: MainThreadMarker) -> System {
    let appearance = NSApplication::sharedApplication(main).effectiveAppearance();
    // SAFETY: constants of AppKit's, there for as long as it is.
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    // The ones with more contrast match the plain one they are made from.
    let is_dark = appearance.bestMatchFromAppearancesWithNames(&NSArray::from_slice(&[light, dark])).is_some_and(|name| &*name == dark);
    // Its colours are other ones in each appearance, and go by whichever one
    // is being drawn in.
    let seen = Cell::new((None, None));
    appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| seen.set((plain(&NSColor::controlAccentColor()), colors()))));
    let (accent, colors) = seen.get();
    System { scheme: if is_dark { Scheme::Dark } else { Scheme::Light }, accent, contrast: false, own: colors.map(Own::Mac) }
}

define_class!(
    // SAFETY: NSObject has no rules for what is made from it, and this has no
    // Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Sender<()>]
    struct Watcher;

    impl Watcher {
        #[unsafe(method(colorsChanged:))]
        fn colors_changed(&self, _: &NSNotification) {
            self.tell();
        }

        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn appearance_changed(&self, _: Option<&NSString>, _: Option<&AnyObject>, _: Option<&AnyObject>, _: *mut c_void) {
            self.tell();
        }
    }
);

impl Watcher {
    fn tell(&self) {
        let _ = self.ivars().try_send(());
    }
}

/// Something comes out each time macOS may look different, for as long as the
/// program runs.
pub fn watch(main: MainThreadMarker) -> Receiver<()> {
    // One is enough however often it is said: it is all asked for again.
    let (tell, heard) = async_channel::bounded(1);
    let new = Watcher::alloc(main).set_ivars(tell);
    // SAFETY: NSObject's init, which takes nothing and gives the object back.
    let watcher: Retained<Watcher> = unsafe { msg_send![super(new), init] };
    // SAFETY: the watcher has both methods, with what AppKit passes to them,
    // and is never freed (below).
    unsafe {
        // Another accent.
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
            &watcher, sel!(colorsChanged:), Some(NSSystemColorsDidChangeNotification), None,
        );
        // Light or dark.
        NSApplication::sharedApplication(main).addObserver_forKeyPath_options_context(
            &watcher, ns_string!("effectiveAppearance"), NSKeyValueObservingOptions::empty(), null_mut(),
        );
    }
    std::mem::forget(watcher);
    heard
}
