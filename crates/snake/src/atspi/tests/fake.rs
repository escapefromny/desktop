//! An in-memory AT-SPI tree for the unit tests: applications, frames and
//! widgets with live action lists, call counting and injected failures.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::atspi::{CallError, NodeRef, Tree, IFACE_ACTION, ROLE_FRAME};

pub const ROOT: &str = "/org/a11y/atspi/accessible/root";
pub const ROLE_PANEL: u32 = 39;
pub const ROLE_DIALOG: u32 = 16;
pub const ROLE_BUTTON: u32 = 43;

#[derive(Clone, Default)]
pub(super) struct Node {
    role: u32,
    state: u64,
    name: String,
    actions: Option<Vec<String>>,
    children: Vec<NodeRef>,
}

#[derive(Default)]
pub(super) struct Inner {
    pub(super) nodes: HashMap<NodeRef, Node>,
    pub(super) pids: HashMap<String, u32>,
    pub(super) calls: Vec<(String, NodeRef)>,
    pub(super) done: Vec<(NodeRef, i32)>,
    pub(super) generation: u64,
    pub(super) fail: HashMap<(String, NodeRef), CallError>,
    /// Per-call outcomes, consumed in order (None = answer normally).
    pub(super) script: HashMap<(String, NodeRef), std::collections::VecDeque<Option<CallError>>>,
    pub(super) do_action_answer: Option<Result<bool, CallError>>,
    /// (method, node) → how long the app takes to answer (a slow app).
    pub(super) delay: HashMap<(String, NodeRef), std::time::Duration>,
    /// How long every other call takes (an app under load).
    pub(super) delay_all: Option<std::time::Duration>,
}

#[derive(Default)]
pub struct FakeTree {
    pub(super) inner: Mutex<Inner>,
}

pub fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

impl FakeTree {
    pub fn new() -> Self {
        let t = FakeTree::default();
        t.inner.lock().unwrap().generation = 1;
        t.inner
            .lock()
            .unwrap()
            .nodes
            .insert(NodeRef::registry(), Node::default());
        t
    }

    /// An application root on the registry, owned by `pid`.
    pub fn app(&self, bus: &str, pid: u32, name: &str) -> NodeRef {
        let r = NodeRef::new(bus, ROOT);
        let mut i = self.inner.lock().unwrap();
        i.nodes.insert(
            r.clone(),
            Node {
                role: 75,
                name: name.into(),
                ..Default::default()
            },
        );
        i.nodes
            .get_mut(&NodeRef::registry())
            .unwrap()
            .children
            .push(r.clone());
        i.pids.insert(bus.into(), pid);
        r
    }

    /// A child of `parent` on the same bus. `actions: None` = no Action
    /// interface.
    pub fn node(
        &self,
        parent: &NodeRef,
        path: &str,
        role: u32,
        name: &str,
        actions: Option<&[&str]>,
    ) -> NodeRef {
        let r = NodeRef::new(parent.bus_name.clone(), path);
        let mut i = self.inner.lock().unwrap();
        i.nodes.insert(
            r.clone(),
            Node {
                role,
                state: 0,
                name: name.into(),
                actions: actions.map(strings),
                children: Vec::new(),
            },
        );
        i.nodes.get_mut(parent).unwrap().children.push(r.clone());
        r
    }

    /// Lists an existing node (of any bus) as a further child of `parent`.
    pub fn link(&self, parent: &NodeRef, child: &NodeRef) {
        let mut i = self.inner.lock().unwrap();
        i.nodes
            .get_mut(parent)
            .unwrap()
            .children
            .push(child.clone());
    }

    pub fn frame(&self, app: &NodeRef, path: &str, title: &str, actions: &[&str]) -> NodeRef {
        self.node(app, path, ROLE_FRAME, title, Some(actions))
    }

    /// Sets a node's state bits (`STATE_FOCUSED`, `STATE_ACTIVE`).
    pub fn set_state(&self, node: &NodeRef, state: u64) {
        self.inner
            .lock()
            .unwrap()
            .nodes
            .get_mut(node)
            .unwrap()
            .state = state;
    }

    pub fn set_actions(&self, node: &NodeRef, actions: &[&str]) {
        self.inner
            .lock()
            .unwrap()
            .nodes
            .get_mut(node)
            .unwrap()
            .actions = Some(strings(actions));
    }

    /// Removes the node (and its subtree's reachability) from the tree.
    pub fn remove(&self, node: &NodeRef) {
        let mut i = self.inner.lock().unwrap();
        i.nodes.remove(node);
        for n in i.nodes.values_mut() {
            n.children.retain(|c| c != node);
        }
    }

    /// Removes an application and everything on its bus.
    pub fn remove_app(&self, bus: &str) {
        let mut i = self.inner.lock().unwrap();
        i.nodes.retain(|r, _| r.bus_name != bus);
        for n in i.nodes.values_mut() {
            n.children.retain(|c| c.bus_name != bus);
        }
        i.pids.remove(bus);
    }

    /// The app's bus name loses its owner, but the registry still lists it
    /// (the app is exiting).
    pub fn drop_owner(&self, bus: &str) {
        self.inner.lock().unwrap().pids.remove(bus);
    }

    /// Waits as `delay` asked (outside the lock).
    async fn slow(&self, method: &str, node: &NodeRef) {
        let d = {
            let i = self.inner.lock().unwrap();
            i.delay
                .get(&(method.to_string(), node.clone()))
                .copied()
                .or(i.delay_all)
        };
        if let Some(d) = d {
            async_io::Timer::after(d).await;
        }
    }
    fn enter(&self, method: &str, node: &NodeRef) -> Result<Node, CallError> {
        let mut i = self.inner.lock().unwrap();
        i.calls.push((method.into(), node.clone()));
        let key = (method.to_string(), node.clone());
        if let Some(Some(e)) = i.script.get_mut(&key).and_then(|q| q.pop_front()) {
            return Err(e);
        }
        if let Some(e) = i.fail.get(&key) {
            return Err(e.clone());
        }
        if !i.pids.contains_key(&node.bus_name) && node != &NodeRef::registry() {
            return Err(CallError::Gone(format!("ServiceUnknown {}", node.bus_name)));
        }
        i.nodes
            .get(node)
            .cloned()
            // GDBus: no object at the path → UnknownMethod.
            .ok_or_else(|| CallError::NotSupported(format!("no object at {node}")))
    }
}

impl Tree for FakeTree {
    async fn children(&self, node: &NodeRef) -> Result<Vec<NodeRef>, CallError> {
        self.slow("children", node).await;
        Ok(self.enter("children", node)?.children)
    }

    async fn role(&self, node: &NodeRef) -> Result<u32, CallError> {
        self.slow("role", node).await;
        Ok(self.enter("role", node)?.role)
    }

    async fn name(&self, node: &NodeRef) -> Result<String, CallError> {
        self.slow("name", node).await;
        Ok(self.enter("name", node)?.name)
    }

    async fn state(&self, node: &NodeRef) -> Result<u64, CallError> {
        self.slow("state", node).await;
        Ok(self.enter("state", node)?.state)
    }

    async fn interfaces(&self, node: &NodeRef) -> Result<Vec<String>, CallError> {
        self.slow("interfaces", node).await;
        let n = self.enter("interfaces", node)?;
        let mut v = vec!["org.a11y.atspi.Accessible".to_string()];
        if n.actions.is_some() {
            v.push(IFACE_ACTION.to_string());
        }
        Ok(v)
    }

    async fn actions(&self, node: &NodeRef) -> Result<Vec<String>, CallError> {
        self.slow("actions", node).await;
        self.enter("actions", node)?
            .actions
            .ok_or_else(|| CallError::NotSupported("no Action interface".into()))
    }

    async fn do_action(&self, node: &NodeRef, index: i32) -> Result<bool, CallError> {
        let n = self.enter("do_action", node)?;
        // Counted before the wait: a DoAction cut off by its deadline was
        // still sent.
        self.slow("do_action", node).await;
        let mut i = self.inner.lock().unwrap();
        if let Some(answer) = i.do_action_answer.clone() {
            if answer == Ok(true) {
                i.done.push((node.clone(), index));
            }
            return answer;
        }
        let len = n.actions.map(|a| a.len()).unwrap_or(0) as i32;
        if index < 0 || index >= len {
            return Ok(false);
        }
        i.done.push((node.clone(), index));
        Ok(true)
    }

    async fn pid_of(&self, bus_name: &str) -> Result<u32, CallError> {
        let mut i = self.inner.lock().unwrap();
        i.calls.push(("pid_of".into(), NodeRef::new(bus_name, "")));
        i.pids
            .get(bus_name)
            .copied()
            .ok_or_else(|| CallError::Gone(format!("NameHasNoOwner {bus_name}")))
    }

    fn generation(&self) -> u64 {
        self.inner.lock().unwrap().generation
    }
}
