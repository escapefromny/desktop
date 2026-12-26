//! An in-memory GTK3-style tree for G1's unit tests: roles, names, state
//! bits, relations, Action entries with key bindings, scripted DoAction
//! effects (a submenu opener switching a stack page), injected failures and
//! delays (`gtk3_fake_ctl.rs`).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use crate::atspi::gtk3::{role, state, ActionEntry, MenuTree, RELATION_POPUP_FOR};
use crate::atspi::{CallError, NodeRef, Tree, ROLE_FRAME};

pub const ON: u64 = state::ENABLED | state::SENSITIVE;

#[derive(Clone, Default)]
struct Node {
    role: u32,
    name: String,
    description: String,
    bits: u64,
    relations: Vec<(u32, Vec<NodeRef>)>,
    actions: Option<Vec<ActionEntry>>,
    children: Vec<NodeRef>,
}

#[derive(Default)]
pub(super) struct Inner {
    nodes: HashMap<NodeRef, Node>,
    pids: HashMap<String, u32>,
    pub(super) calls: Vec<(String, NodeRef)>,
    pub(super) done: Vec<(NodeRef, i32)>,
    pub(super) generation: u64,
    pub(super) fail: HashMap<(String, NodeRef), CallError>,
    /// DoAction on the key node replaces the children of .0 with .1.
    effects: HashMap<NodeRef, (NodeRef, Vec<NodeRef>)>,
    pub(super) answer: Option<bool>,
    /// Like ZbusTree: generation 0 until the first call connects.
    pub(super) lazy: bool,
    /// (method, node) → how long the app takes to answer (a hung app).
    pub(super) delay: HashMap<(String, NodeRef), Duration>,
    /// How long every other call takes (an app under load).
    pub(super) delay_all: Option<Duration>,
}

#[derive(Default)]
pub struct Gtk3Fake {
    pub(super) inner: Mutex<Inner>,
    next: Mutex<u32>,
}

pub fn click(key: &str) -> Vec<(&'static str, String)> {
    vec![("Click", key.to_string())]
}

impl Gtk3Fake {
    pub fn new() -> Self {
        let t = Gtk3Fake::default();
        {
            let mut i = t.inner.lock().unwrap();
            i.generation = 1;
            i.nodes.insert(NodeRef::registry(), Node::default());
        }
        t
    }

    /// An app owned by `pid` with one frame; returns the frame.
    pub fn app_frame(&self, bus: &str, pid: u32, title: &str) -> NodeRef {
        let app = NodeRef::new(bus, "/org/a11y/atspi/accessible/root");
        {
            let mut i = self.inner.lock().unwrap();
            i.nodes.insert(
                app.clone(),
                Node {
                    role: 75,
                    ..Default::default()
                },
            );
            i.nodes
                .get_mut(&NodeRef::registry())
                .unwrap()
                .children
                .push(app.clone());
            i.pids.insert(bus.into(), pid);
        }
        self.add(&app, ROLE_FRAME, title, ON)
    }

    /// A child of `parent` with a fresh numeric path.
    pub fn add(&self, parent: &NodeRef, role: u32, name: &str, bits: u64) -> NodeRef {
        let mut n = self.next.lock().unwrap();
        *n += 1;
        let r = NodeRef::new(parent.bus_name.clone(), format!("/a/{}", *n));
        let mut i = self.inner.lock().unwrap();
        let node = Node {
            role,
            name: name.into(),
            bits,
            ..Default::default()
        };
        i.nodes.insert(r.clone(), node);
        i.nodes.get_mut(parent).unwrap().children.push(r.clone());
        r
    }

    /// A node with an Action interface listing `actions` (name, binding).
    pub fn item(&self, parent: &NodeRef, role: u32, name: &str, bits: u64, key: &str) -> NodeRef {
        let r = self.add(parent, role, name, bits);
        self.set_actions(&r, click(key));
        r
    }

    pub fn set_actions<S: Into<String>>(&self, node: &NodeRef, actions: Vec<(&str, S)>) {
        let list = actions
            .into_iter()
            .map(|(n, k)| ActionEntry {
                name: n.into(),
                key_binding: k.into(),
            })
            .collect();
        self.with(node, |n| n.actions = Some(list));
    }

    pub fn set_bits(&self, node: &NodeRef, bits: u64) {
        self.with(node, |n| n.bits = bits);
    }

    pub fn set_name(&self, node: &NodeRef, name: &str) {
        self.with(node, |n| n.name = name.into());
    }

    pub fn set_description(&self, node: &NodeRef, d: &str) {
        self.with(node, |n| n.description = d.into());
    }

    pub fn popup_for(&self, popover: &NodeRef, owner: &NodeRef) {
        let owner = owner.clone();
        self.with(popover, |n| {
            n.relations.push((RELATION_POPUP_FOR, vec![owner]))
        });
    }

    /// Detaches `node` from its parent without deleting it (a hidden page).
    pub fn detach(&self, node: &NodeRef) {
        let mut i = self.inner.lock().unwrap();
        for n in i.nodes.values_mut() {
            n.children.retain(|c| c != node);
        }
    }

    /// Deletes the node: calls on it fail as on a finalized GTK object.
    pub fn remove(&self, node: &NodeRef) {
        self.detach(node);
        self.inner.lock().unwrap().nodes.remove(node);
    }

    /// DoAction on `on` makes `parent`'s children `children`.
    pub fn effect(&self, on: &NodeRef, parent: &NodeRef, children: Vec<NodeRef>) {
        self.inner
            .lock()
            .unwrap()
            .effects
            .insert(on.clone(), (parent.clone(), children));
    }

    pub fn set_children(&self, node: &NodeRef, children: Vec<NodeRef>) {
        self.with(node, |n| n.children = children);
    }

    /// Lists an existing node (of any bus) as a further child of `parent`.
    pub fn link(&self, parent: &NodeRef, child: &NodeRef) {
        let child = child.clone();
        self.with(parent, |n| n.children.push(child));
    }

    /// Generation 0 until the first call, then 1 (ZbusTree connects lazily).
    pub fn children_of(&self, node: &NodeRef) -> Vec<NodeRef> {
        self.inner.lock().unwrap().nodes[node].children.clone()
    }

    fn with(&self, node: &NodeRef, f: impl FnOnce(&mut Node)) {
        f(self.inner.lock().unwrap().nodes.get_mut(node).unwrap())
    }

    /// Waits as `delay` asked (outside the lock), then answers.
    async fn call(&self, method: &str, node: &NodeRef) -> Result<Node, CallError> {
        let d = {
            let i = self.inner.lock().unwrap();
            let d = i.delay.get(&(method.to_string(), node.clone())).copied();
            d.or(i.delay_all)
        };
        if let Some(d) = d {
            async_io::Timer::after(d).await;
        }
        self.enter(method, node)
    }

    fn enter(&self, method: &str, node: &NodeRef) -> Result<Node, CallError> {
        let mut i = self.inner.lock().unwrap();
        i.calls.push((method.into(), node.clone()));
        if i.lazy && i.generation == 0 {
            i.generation = 1;
        }
        if let Some(e) = i.fail.get(&(method.to_string(), node.clone())) {
            return Err(e.clone());
        }
        i.nodes
            .get(node)
            .cloned()
            .ok_or_else(|| CallError::Gone(format!("UnknownObject {node}")))
    }
}

impl Tree for Gtk3Fake {
    async fn children(&self, node: &NodeRef) -> Result<Vec<NodeRef>, CallError> {
        Ok(self.call("children", node).await?.children)
    }
    async fn role(&self, node: &NodeRef) -> Result<u32, CallError> {
        Ok(self.call("role", node).await?.role)
    }
    async fn name(&self, node: &NodeRef) -> Result<String, CallError> {
        Ok(self.call("name", node).await?.name)
    }
    async fn state(&self, node: &NodeRef) -> Result<u64, CallError> {
        Ok(self.call("state", node).await?.bits)
    }
    async fn interfaces(&self, node: &NodeRef) -> Result<Vec<String>, CallError> {
        self.call("interfaces", node).await?;
        Ok(vec!["org.a11y.atspi.Accessible".into()])
    }
    async fn actions(&self, node: &NodeRef) -> Result<Vec<String>, CallError> {
        Ok(self
            .action_entries(node)
            .await?
            .into_iter()
            .map(|a| a.name)
            .collect())
    }
    async fn do_action(&self, node: &NodeRef, index: i32) -> Result<bool, CallError> {
        let n = self.enter("do_action", node)?;
        let (answer, delay) = {
            let mut i = self.inner.lock().unwrap();
            let delay = i
                .delay
                .get(&("do_action".to_string(), node.clone()))
                .copied();
            let len = n.actions.map(|a| a.len()).unwrap_or(0) as i32;
            let answer = match i.answer {
                Some(a) => a,
                None if index < 0 || index >= len => false,
                None => {
                    i.done.push((node.clone(), index));
                    if let Some((parent, kids)) = i.effects.get(node).cloned() {
                        i.nodes.get_mut(&parent).unwrap().children = kids;
                    }
                    true
                }
            };
            (answer, delay)
        };
        // The action ran before the answer: a DoAction cut off by its
        // deadline still happened.
        if let Some(d) = delay {
            async_io::Timer::after(d).await;
        }
        Ok(answer)
    }
    async fn pid_of(&self, bus_name: &str) -> Result<u32, CallError> {
        let i = self.inner.lock().unwrap();
        i.pids
            .get(bus_name)
            .copied()
            .ok_or_else(|| CallError::Gone(bus_name.into()))
    }
    fn generation(&self) -> u64 {
        self.inner.lock().unwrap().generation
    }
}

impl MenuTree for Gtk3Fake {
    async fn relations(&self, node: &NodeRef) -> Result<Vec<(u32, Vec<NodeRef>)>, CallError> {
        Ok(self.call("relations", node).await?.relations)
    }
    async fn description(&self, node: &NodeRef) -> Result<String, CallError> {
        Ok(self.call("description", node).await?.description)
    }
    async fn action_entries(&self, node: &NodeRef) -> Result<Vec<ActionEntry>, CallError> {
        self.call("action_entries", node)
            .await?
            .actions
            .ok_or_else(|| CallError::NotSupported("no Action interface".into()))
    }
}

pub use role::*;
