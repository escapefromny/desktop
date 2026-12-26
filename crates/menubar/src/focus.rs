//! Whose menus to show, learned by listening to the extension.
//!
//! Only GNOME Shell knows which window has the focus, and the extension tells
//! snake in FocusChanged. While the bar is a plain window it hears those calls
//! and snake's answers on the bus. Two things follow from being a window:
//!
//! - Clicking the bar focuses it, and the extension tells snake so. That is
//!   not an app to show, and snake then serves the bar's own menus. So before
//!   the bar asks snake anything it repeats the last real FocusChanged.
//! - It must not do that unasked: snake may answer with MenusChanged, which
//!   makes the extension repeat its own, and the two would go on for ever.
//!
//! A host that says what is focused replaces this file.
use std::collections::HashMap;

use crate::wire::{self, Reply};

/// The arguments of FocusChanged: app id, title, window, pid, bus name, and
/// the menubar, app menu, app actions and window actions paths.
pub type Args = (String, String, u32, u32, String, String, String, String, String);

fn window(args: &Args) -> u32 {
    args.2
}

#[derive(Debug)]
struct Call {
    window: u32,
    number: u64,
}

#[derive(Debug)]
pub struct Focus {
    /// The bar's own app id.
    own: String,
    /// The window snake was last told of.
    told: Option<u32>,
    /// The last focus that was not the bar.
    app: Option<Args>,
    calls: HashMap<(String, u32), Call>,
    number: u64,
    /// The number of the last call about an app's window.
    newest: u64,
}

impl Focus {
    pub fn new(own: &str) -> Focus {
        Focus { own: own.into(), told: None, app: None, calls: HashMap::new(), number: 0, newest: 0 }
    }

    /// Someone called FocusChanged.
    pub fn called(&mut self, sender: &str, serial: u32, args: Args) {
        self.told = Some(window(&args));
        self.number += 1;
        if args.0 == self.own {
            return;
        }
        self.newest = self.number;
        // Older calls no longer matter, answered or not.
        self.calls.clear();
        self.calls.insert((sender.into(), serial), Call { window: window(&args), number: self.number });
        self.app = Some(args);
    }

    /// snake answered `to`'s call `serial` with `json`: the bar to show, if
    /// it answers the newest call about an app.
    pub fn answered(&mut self, to: &str, serial: u32, json: &str) -> Option<Shown> {
        let call = self.calls.remove(&(to.to_string(), serial))?;
        if call.number != self.newest {
            return None;
        }
        let reply = wire::parse(json).ok()?;
        Some(Shown { window: call.window, reply })
    }

    /// The window of the app that is shown, or 0.
    pub fn window(&self) -> u32 {
        self.app.as_ref().map_or(0, window)
    }

    /// The call to repeat before asking snake about the shown app's menus.
    pub fn repeat(&self) -> Option<Args> {
        let app = self.app.as_ref()?;
        (self.told != Some(window(app))).then(|| app.clone())
    }
}

/// What the bar shows: a window's menus.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub window: u32,
    pub reply: Reply,
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: &str = "com.escapefromny.menubar";
    const FILES: &str = r#"{"app_name":"Files","items":[]}"#;

    fn args(app: &str, window: u32) -> Args {
        let s = String::new;
        (app.into(), "title".into(), window, 1, s(), s(), s(), s(), s())
    }

    #[test]
    fn an_answer_is_matched_to_its_call() {
        let mut f = Focus::new(BAR);
        f.called(":1.5", 7, args("files", 10));
        assert_eq!(f.answered(":1.6", 7, FILES), None, "another caller's");
        assert_eq!(f.answered(":1.5", 8, FILES), None, "another call's");
        let shown = f.answered(":1.5", 7, FILES).unwrap();
        assert_eq!((shown.window, shown.reply.app_name.as_str()), (10, "Files"));
        assert_eq!(f.answered(":1.5", 7, FILES), None, "only once");
    }

    #[test]
    fn a_slow_app_does_not_overwrite_the_next() {
        let mut f = Focus::new(BAR);
        f.called(":1.5", 1, args("slow", 10));
        f.called(":1.5", 2, args("fast", 11));
        assert_eq!(f.answered(":1.5", 2, FILES).unwrap().window, 11);
        assert_eq!(f.answered(":1.5", 1, FILES), None);
    }

    #[test]
    fn the_bar_itself_is_never_shown_and_is_undone_when_asking() {
        let mut f = Focus::new(BAR);
        assert_eq!(f.repeat(), None, "nothing to go back to yet");
        f.called(":1.5", 1, args("files", 10));
        assert_eq!(f.repeat(), None, "snake knows");
        f.called(":1.5", 2, args(BAR, 99));
        assert_eq!(f.answered(":1.5", 2, FILES), None);
        assert_eq!(f.repeat(), Some(args("files", 10)));
        f.called(":1.9", 1, args("files", 10));
        assert_eq!(f.repeat(), None);
    }

    #[test]
    fn an_answer_that_lands_after_the_bar_took_the_focus_still_counts() {
        let mut f = Focus::new(BAR);
        f.called(":1.5", 1, args("files", 10));
        f.called(":1.5", 2, args(BAR, 99));
        assert_eq!(f.answered(":1.5", 1, FILES).unwrap().window, 10);
    }

    #[test]
    fn an_answer_that_is_not_json_shows_nothing() {
        let mut f = Focus::new(BAR);
        f.called(":1.5", 1, args("files", 10));
        assert_eq!(f.answered(":1.5", 1, "oops"), None);
    }
}
