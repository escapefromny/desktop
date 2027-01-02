//! How a shortcut is written.
use gpui::{KeyBinding, Modifiers};

/// `binding`'s keys, as this system writes them.
pub fn written(binding: &KeyBinding) -> String {
    let keys = binding.keystrokes().iter().map(|k| write(k.modifiers(), k.key(), cfg!(target_os = "macos")));
    keys.collect::<Vec<_>>().join(" ")
}

fn write(held: &Modifiers, key: &str, mac: bool) -> String {
    // In the order each system lists them.
    let names = if mac { ["⌃", "⌥", "⇧", "⌘"] } else { ["Ctrl+", "Alt+", "Shift+", "Super+"] };
    let held = [held.control, held.alt, held.shift, held.platform];
    let mut text: String = names.into_iter().zip(held).filter_map(|(name, held)| held.then_some(name)).collect();
    let mut letters = key.chars();
    text.extend(letters.next().into_iter().flat_map(char::to_uppercase));
    text.push_str(letters.as_str());
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_system_writes_them_its_own_way() {
        let held = Modifiers { alt: true, shift: true, platform: true, ..Modifiers::default() };
        assert_eq!(write(&held, "c", true), "⌥⇧⌘C");
        let held = Modifiers { control: true, shift: true, ..Modifiers::default() };
        assert_eq!(write(&held, "f", false), "Ctrl+Shift+F");
        assert_eq!(write(&Modifiers::default(), "pageup", false), "Pageup");
    }
}
