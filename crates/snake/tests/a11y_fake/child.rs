//! Widgets added to a window's frame while the test runs (a new tab, a
//! search bar built on demand): nodes a walk made before does not know.

use std::time::Duration;

use zbus::zvariant::OwnedObjectPath;

use super::{ACCESSIBLE, ACTION};

struct ChildNode {
    /// How long GetChildren takes (a walk's visit of this node).
    delay: Duration,
}

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl ChildNode {
    fn get_children(&self) -> Vec<(String, OwnedObjectPath)> {
        std::thread::sleep(self.delay);
        vec![]
    }
    fn get_role(&self) -> u32 {
        39
    }
    fn get_interfaces(&self) -> Vec<String> {
        vec![ACCESSIBLE.into(), ACTION.into()]
    }
    fn get_state(&self) -> Vec<u32> {
        vec![0, 0]
    }
    #[zbus(property)]
    fn name(&self) -> String {
        String::new()
    }
}

struct ChildActions(Vec<String>);

#[zbus::interface(name = "org.a11y.atspi.Action")]
impl ChildActions {
    fn get_actions(&self) -> Vec<(String, String, String)> {
        self.0
            .iter()
            .map(|n| (n.clone(), String::new(), String::new()))
            .collect()
    }
    fn do_action(&self, _index: i32) -> bool {
        true
    }
}

impl super::World {
    /// Adds a child listing `actions` to window `window_id`'s frame; a walk
    /// visiting it takes `delay` longer.
    pub fn add_child(&self, window_id: u32, actions: &[&str], delay: Duration) {
        let i = window_id as usize - 1;
        let frame = &self.frames[i];
        let path = format!("/f{i}/c{}", frame.children.lock().unwrap().len());
        let server = self._app.as_ref().expect("the app is up").object_server();
        server.at(path.as_str(), ChildNode { delay }).unwrap();
        server
            .at(
                path.as_str(),
                ChildActions(actions.iter().map(|a| a.to_string()).collect()),
            )
            .unwrap();
        frame.children.lock().unwrap().push(path);
    }
}
