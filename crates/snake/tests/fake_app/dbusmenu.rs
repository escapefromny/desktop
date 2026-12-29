//! The dbusmenu fake app: a com.canonical.dbusmenu tree registered with
//! snake's Registrar, which can block its whole connection on one method.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use zbus::blocking::{connection, Connection};
use zbus::interface;
use zbus::zvariant::OwnedValue;

use super::{ov, Log, DBUSMENU_PATH};

/// A dbusmenu node: id, label, shortcut keys, children.
pub struct Node {
    pub id: i32,
    pub label: &'static str,
    pub shortcut: &'static [&'static str],
    pub children: Vec<Node>,
}

pub fn node(id: i32, label: &'static str, shortcut: &'static [&'static str], children: Vec<Node>) -> Node {
    Node { id, label, shortcut, children }
}

type Layout = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

fn layout(n: &Node) -> Layout {
    let mut props: HashMap<String, OwnedValue> = HashMap::new();
    if !n.label.is_empty() {
        props.insert("label".into(), ov(n.label));
    }
    if !n.children.is_empty() {
        props.insert("children-display".into(), ov("submenu"));
    }
    if !n.shortcut.is_empty() {
        let combo: Vec<String> = n.shortcut.iter().map(|s| s.to_string()).collect();
        props.insert("shortcut".into(), ov(vec![combo]));
    }
    let children = n.children.iter().map(|c| ov(layout(c))).collect();
    (n.id, props, children)
}

fn find(n: &Node, id: i32) -> Option<&Node> {
    if n.id == id {
        return Some(n);
    }
    n.children.iter().find_map(|c| find(c, id))
}

/// A dbusmenu method the fake can be told to block on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    GetLayout,
    AboutToShow,
    Event,
}

/// The one method that blocks: on every id, or only on `id` (the parent
/// for GetLayout), for `ms`.
#[derive(Clone, Copy)]
struct Block {
    method: Method,
    id: Option<i32>,
    ms: u64,
}

type BlockSwitch = Arc<Mutex<Option<Block>>>;

/// Blocks the app's whole connection, as a busy main loop does, when the
/// switch names this call: none of its other calls are answered meanwhile.
fn block_if(switch: &BlockSwitch, method: Method, id: i32) {
    let Some(b) = *switch.lock().unwrap() else { return };
    if b.method == method && b.id.is_none_or(|only| only == id) {
        std::thread::sleep(Duration::from_millis(b.ms));
    }
}

/// A tree that replaces the app's, with no signal, once the next read of
/// the whole tree (GetLayout of depth -1) is answered (`DbusmenuApp::fill_after_next_layout`).
type Fill = Arc<Mutex<Option<Node>>>;

struct Dbusmenu {
    root: Arc<Mutex<Node>>,
    log: Log,
    block: BlockSwitch,
    fill: Fill,
}

#[interface(name = "com.canonical.dbusmenu")]
impl Dbusmenu {
    fn get_layout(&self, parent: i32, depth: i32, _props: Vec<String>) -> (u32, Layout) {
        self.log.lock().unwrap().push(format!("GetLayout {parent}"));
        block_if(&self.block, Method::GetLayout, parent);
        let mut root = self.root.lock().unwrap();
        let answer = layout(find(&root, parent).unwrap_or(&root));
        if depth == -1 {
            if let Some(filled) = self.fill.lock().unwrap().take() {
                *root = filled;
            }
        }
        (1, answer)
    }

    fn about_to_show(&self, id: i32) -> bool {
        self.log.lock().unwrap().push(format!("AboutToShow {id}"));
        block_if(&self.block, Method::AboutToShow, id);
        false
    }

    fn event(&self, id: i32, event_id: String, _data: OwnedValue, _timestamp: u32) {
        self.log.lock().unwrap().push(format!("Event {id} {event_id}"));
        block_if(&self.block, Method::Event, id);
    }
}

/// A dbusmenu app, registered with snake's Registrar for window `wid`.
pub struct DbusmenuApp {
    pub conn: Connection,
    pub log: Log,
    block: BlockSwitch,
    root: Arc<Mutex<Node>>,
    fill: Fill,
}

impl DbusmenuApp {
    pub fn new(address: &str, root: Node) -> Self {
        let log: Log = Arc::default();
        let block: BlockSwitch = Arc::default();
        let (root, fill): (_, Fill) = (Arc::new(Mutex::new(root)), Arc::default());
        let served = Dbusmenu { root: root.clone(), log: log.clone(), block: block.clone(), fill: fill.clone() };
        let conn = connection::Builder::address(address).unwrap().serve_at(DBUSMENU_PATH, served).unwrap().build().unwrap();
        DbusmenuApp { conn, log, block, root, fill }
    }

    /// Once the next read of the whole tree (GetLayout of depth -1, the
    /// last call of snake's read on focus) is answered, `root` replaces
    /// the tree, with no LayoutUpdated: a fill that lands before snake's layout watch
    /// matches the signal.
    pub fn fill_after_next_layout(&self, root: Node) {
        *self.fill.lock().unwrap() = Some(root);
    }

    /// Replaces the menu tree; `emit_layout_updated` tells snake.
    pub fn set_root(&self, root: Node) {
        *self.root.lock().unwrap() = root;
    }

    /// From now on, GetLayout blocks the whole app for `ms` (S1-9); 0
    /// unblocks.
    pub fn set_layout_block(&self, ms: u64) {
        self.set_block(Method::GetLayout, None, ms);
    }

    /// From now on, `method` blocks the whole app for `ms`, on every id or
    /// only on `id`; every other method answers at once. 0 unblocks.
    pub fn set_block(&self, method: Method, id: Option<i32>, ms: u64) {
        *self.block.lock().unwrap() = (ms > 0).then_some(Block { method, id, ms });
    }

    pub fn register(&self, wid: u32) {
        let path = zbus::zvariant::ObjectPath::try_from(DBUSMENU_PATH).unwrap();
        self.registrar("RegisterWindow", &(wid, path));
    }

    pub fn unregister(&self, wid: u32) {
        self.registrar("UnregisterWindow", &(wid,));
    }

    fn registrar(&self, method: &str, body: &(impl serde::Serialize + zbus::zvariant::DynamicType)) {
        let name = "com.canonical.AppMenu.Registrar";
        self.conn.call_method(Some(name), "/com/canonical/AppMenu/Registrar", Some(name), method, body).unwrap();
    }

    pub fn emit_layout_updated(&self) {
        self.conn
            .emit_signal(None::<&str>, DBUSMENU_PATH, "com.canonical.dbusmenu", "LayoutUpdated", &(2u32, 0i32))
            .unwrap();
    }
}
