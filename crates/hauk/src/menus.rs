//! Which window has its menu where, and what snake is still to be told of
//! it. An app may say where a menu is before its window is there, change it,
//! or give a window another one. Pure.
#![deny(unsafe_code)]

use std::collections::BTreeMap;

/// What to tell snake: window `window` has its menu at `path` of `service`,
/// or, with both empty, none.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Said {
    pub(crate) window: u32,
    pub(crate) service: String,
    pub(crate) path: String,
}

#[derive(Debug, Default)]
struct Menu {
    service: String,
    path: String,
    window: Option<u32>,
}

/// The menus there are, by a number each has for itself. The later one of
/// two for the same window counts.
#[derive(Debug, Default)]
pub(crate) struct Menus {
    last: u64,
    all: BTreeMap<u64, Menu>,
}

impl Menus {
    pub(crate) const fn new() -> Menus {
        Menus {
            last: 0,
            all: BTreeMap::new(),
        }
    }

    /// The number of a new menu.
    pub(crate) fn add(&mut self) -> u64 {
        self.last += 1;
        self.all.insert(self.last, Menu::default());
        self.last
    }

    /// The app says where menu `n` is.
    pub(crate) fn address(&mut self, n: u64, service: String, path: String) -> Option<Said> {
        let menu = self.all.get_mut(&n)?;
        if (&menu.service, &menu.path) == (&service, &path) {
            return None;
        }
        (menu.service, menu.path) = (service, path);
        let window = menu.window?;
        self.says(window)
    }

    /// The window of menu `n` is there. It may be another one than before,
    /// after the app hid the old one.
    pub(crate) fn window(&mut self, n: u64, window: u32) -> Vec<Said> {
        let Some(menu) = self.all.get_mut(&n) else {
            return Vec::new();
        };
        if menu.window == Some(window) {
            return Vec::new();
        }
        let before = menu.window.replace(window);
        before
            .map(|w| self.says_or_none(w))
            .into_iter()
            .chain(self.says(window))
            .collect()
    }

    /// Menu `n` is gone, or its window is.
    pub(crate) fn remove(&mut self, n: u64) -> Option<Said> {
        let window = self.all.remove(&n)?.window?;
        Some(self.says_or_none(window))
    }

    fn says_or_none(&self, window: u32) -> Said {
        self.says(window).unwrap_or(Said {
            window,
            service: String::new(),
            path: String::new(),
        })
    }

    fn says(&self, window: u32) -> Option<Said> {
        let menu = self
            .all
            .values()
            .rev()
            .find(|m| m.window == Some(window) && !m.path.is_empty())?;
        Some(Said {
            window,
            service: menu.service.clone(),
            path: menu.path.clone(),
        })
    }

    /// Everything, for a snake that has just started.
    pub(crate) fn everything(&self) -> Vec<Said> {
        let mut windows: Vec<u32> = self.all.values().filter_map(|m| m.window).collect();
        windows.sort_unstable();
        windows.dedup();
        windows.into_iter().filter_map(|w| self.says(w)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to(window: u32, path: &str) -> Said {
        let service = if path.is_empty() { "" } else { ":1.5" };
        Said {
            window,
            service: service.into(),
            path: path.into(),
        }
    }

    fn said(window: u32, path: &str) -> Option<Said> {
        Some(to(window, path))
    }

    fn address(m: &mut Menus, n: u64, path: &str) -> Option<Said> {
        m.address(n, ":1.5".into(), path.into())
    }

    #[test]
    fn says_it_once_both_are_known_in_either_order() {
        let mut m = Menus::new();
        let a = m.add();
        assert_eq!(address(&mut m, a, "/a"), None);
        assert_eq!(m.window(a, 7), [to(7, "/a")]);
        assert_eq!(m.window(a, 7), [], "said");
        assert_eq!(address(&mut m, a, "/a"), None, "said");

        let b = m.add();
        assert_eq!(m.window(b, 8), []);
        assert_eq!(address(&mut m, b, "/b"), said(8, "/b"));
        assert_eq!(address(&mut m, b, "/c"), said(8, "/c"), "another one now");
    }

    #[test]
    fn says_when_it_is_gone() {
        let mut m = Menus::new();
        let (a, never) = (m.add(), m.add());
        address(&mut m, a, "/a");
        m.window(a, 7);
        assert_eq!(m.remove(a), said(7, ""));
        assert_eq!(m.remove(a), None);
        address(&mut m, never, "/n");
        assert_eq!(m.remove(never), None, "nothing was said of it");
        assert_eq!(m.window(never, 9), []);
        assert_eq!(address(&mut m, a, "/late"), None);
        assert!(m.everything().is_empty());
    }

    #[test]
    fn a_window_that_was_hidden_is_another_one_when_it_is_back() {
        let mut m = Menus::new();
        let a = m.add();
        address(&mut m, a, "/a");
        m.window(a, 7);
        assert_eq!(m.window(a, 8), [to(7, ""), to(8, "/a")]);
        assert_eq!(m.remove(a), said(8, ""));
    }

    #[test]
    fn the_later_menu_of_a_window_counts() {
        // Qt gives a window a second menu, and lets the first one go after.
        let mut m = Menus::new();
        let (a, b) = (m.add(), m.add());
        address(&mut m, a, "/a");
        m.window(a, 7);
        m.window(b, 7);
        assert_eq!(address(&mut m, b, "/b"), said(7, "/b"));
        assert_eq!(m.remove(a), said(7, "/b"));
        let c = m.add();
        m.window(c, 7);
        address(&mut m, c, "/c");
        assert_eq!(m.remove(c), said(7, "/b"), "the one before is back");
    }

    #[test]
    fn tells_a_new_snake_everything() {
        let mut m = Menus::new();
        for (window, path) in [(9, "/x"), (3, "/y"), (4, "")] {
            let n = m.add();
            m.window(n, window);
            address(&mut m, n, path);
        }
        let waiting = m.add();
        address(&mut m, waiting, "/z");
        let all: Vec<_> = m
            .everything()
            .into_iter()
            .map(|s| (s.window, s.path))
            .collect();
        assert_eq!(all, [(3, "/y".to_string()), (9, "/x".to_string())]);
    }
}
