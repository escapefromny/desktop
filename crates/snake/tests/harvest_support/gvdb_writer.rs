//! A GResource (GVDB) writer for tests, laid out the way
//! glib-compile-resources does it: one hash table whose items are path
//! segments (directories are `L` lists of their children, files are `v`
//! values holding `(uuay)`), hashed with djb2 into per-item buckets.

use std::collections::BTreeMap;

pub struct Entry {
    pub path: String,
    pub data: Vec<u8>,
    pub compressed: bool,
}

#[derive(Default)]
pub struct GResourceBuilder {
    entries: Vec<Entry>,
}

fn djb(key: &str) -> u32 {
    key.bytes().fold(5381u32, |h, b| h.wrapping_mul(33).wrapping_add(b as i8 as i32 as u32))
}

struct Node {
    full: String,
    key: String,
    parent: Option<usize>,
    children: Vec<usize>,
    file: Option<usize>,
}

impl GResourceBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn file(mut self, path: &str, data: &[u8]) -> Self {
        self.entries.push(Entry { path: path.into(), data: data.to_vec(), compressed: false });
        self
    }

    /// A zlib-compressed entry (G_RESOURCE_FLAGS_COMPRESSED).
    pub fn compressed(mut self, path: &str, data: &[u8]) -> Self {
        self.entries.push(Entry { path: path.into(), data: data.to_vec(), compressed: true });
        self
    }

    fn nodes(&self) -> Vec<Node> {
        let mut nodes: Vec<Node> = Vec::new();
        let mut by_full: BTreeMap<String, usize> = BTreeMap::new();
        let mut get = |nodes: &mut Vec<Node>, full: String, key: String, parent: Option<usize>| -> usize {
            if let Some(i) = by_full.get(&full) {
                return *i;
            }
            nodes.push(Node { full: full.clone(), key, parent, children: vec![], file: None });
            let i = nodes.len() - 1;
            by_full.insert(full, i);
            if let Some(p) = parent {
                nodes[p].children.push(i);
            }
            i
        };
        for (fi, e) in self.entries.iter().enumerate() {
            let mut parent = Some(get(&mut nodes, "/".into(), "/".into(), None));
            let segs: Vec<&str> = e.path.trim_start_matches('/').split('/').collect();
            let mut full = String::from("/");
            for (k, seg) in segs.iter().enumerate() {
                let last = k == segs.len() - 1;
                let key = if last { seg.to_string() } else { format!("{seg}/") };
                full.push_str(&key);
                let i = get(&mut nodes, full.clone(), key, parent);
                if last {
                    nodes[i].file = Some(fi);
                }
                parent = Some(i);
            }
        }
        nodes
    }

    fn value(e: &Entry) -> Vec<u8> {
        let (size, flags, payload) = if e.compressed {
            (e.data.len(), 1u32, miniz_oxide::deflate::compress_to_vec_zlib(&e.data, 6))
        } else {
            let mut d = e.data.clone();
            d.push(0); // glib-compile-resources' trailing NUL
            (e.data.len(), 0u32, d)
        };
        let mut v = Vec::new();
        v.extend_from_slice(&(size as u32).to_le_bytes());
        v.extend_from_slice(&flags.to_le_bytes());
        v.extend_from_slice(&payload);
        v.push(0);
        v.extend_from_slice(b"(uuay)");
        v
    }

    /// The bundle's bytes.
    pub fn build(&self) -> Vec<u8> {
        let nodes = self.nodes();
        let n = nodes.len();
        let n_buckets = n.max(1);
        let bucket_of = |i: usize| djb(&nodes[i].full) as usize % n_buckets;
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|i| (bucket_of(*i), *i));
        let mut new_index = vec![0u32; n];
        for (pos, old) in order.iter().enumerate() {
            new_index[*old] = pos as u32;
        }
        let buckets: Vec<u32> = (0..n_buckets).map(|b| order.iter().filter(|i| bucket_of(**i) < b).count() as u32).collect();
        let table_len = 8 + n_buckets * 4 + n * 24;
        let mut out = vec![0u8; 24 + table_len];
        out[..8].copy_from_slice(b"GVariant");
        put(&mut out, 16, 24);
        put(&mut out, 20, (24 + table_len) as u32);
        put(&mut out, 24, 0);
        put(&mut out, 28, n_buckets as u32);
        for (b, v) in buckets.iter().enumerate() {
            put(&mut out, 32 + b * 4, *v);
        }
        let items_at = 32 + n_buckets * 4;
        for (pos, old) in order.iter().enumerate() {
            let node = &nodes[*old];
            let key_start = out.len();
            out.extend_from_slice(node.key.as_bytes());
            let (kind, value) = match node.file {
                Some(fi) => (b'v', Self::value(&self.entries[fi])),
                None => (b'L', node.children.iter().flat_map(|c| new_index[*c].to_le_bytes()).collect()),
            };
            let align = if kind == b'v' { 8 } else { 4 };
            while !out.len().is_multiple_of(align) {
                out.push(0);
            }
            let vstart = out.len();
            out.extend_from_slice(&value);
            let at = items_at + pos * 24;
            put(&mut out, at, djb(&node.full));
            put(&mut out, at + 4, node.parent.map_or(u32::MAX, |p| new_index[p]));
            put(&mut out, at + 8, key_start as u32);
            out[at + 12..at + 14].copy_from_slice(&(node.key.len() as u16).to_le_bytes());
            out[at + 14] = kind;
            put(&mut out, at + 16, vstart as u32);
            let end = out.len() as u32;
            put(&mut out, at + 20, end);
        }
        out
    }
}

pub fn put(buf: &mut [u8], at: usize, v: u32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
