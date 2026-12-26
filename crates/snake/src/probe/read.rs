//! Reading an opened `AdwShortcutsDialog` over AT-SPI.
//!
//! libadwaita 1.9 exposes the dialog (role DIALOG) under the app; each
//! section is a LIST whose nearest GROUPING ancestor carries the section
//! title (empty for an untitled section); each item is a LIST_ITEM holding
//! one GROUPING with two children: the title's container (its first LABEL
//! is the title) and the accelerator LABEL, whose name is the printed
//! accelerators and whose non-LABEL children are one per alternative
//! (LABELs between them are the `/` separators). Anything else is an
//! error, never a guess.

/// An accessible: (bus name, object path).
pub(crate) type Node = (String, String);

/// AT-SPI roles (`AtspiRole`).
pub(crate) const ROLE_DIALOG: u32 = 16;
pub(crate) const ROLE_LABEL: u32 = 29;
pub(crate) const ROLE_LIST: u32 = 31;
pub(crate) const ROLE_LIST_ITEM: u32 = 32;
pub(crate) const ROLE_GROUPING: u32 = 99;

/// Most accessibles one read visits (an app with its dialog open has
/// under a thousand).
pub(crate) const MAX_NODES: usize = 20_000;

/// The calls a read needs; the live one is over the private a11y bus.
pub(crate) trait Tree {
    fn role(&self, node: &Node) -> Result<u32, String>;
    fn name(&self, node: &Node) -> Result<String, String>;
    fn children(&self, node: &Node) -> Result<Vec<Node>, String>;
}

/// One item as the dialog shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ShownItem {
    pub(crate) title: String,
    /// The accelerator label's name (`Shift+Ctrl+Z`, `Return Ctrl+O`).
    pub(crate) label: String,
    /// How many alternatives the label shows.
    pub(crate) alternatives: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ShownSection {
    pub(crate) title: String,
    pub(crate) items: Vec<ShownItem>,
}

/// The first DIALOG under `root`, breadth first.
pub(crate) fn find_dialog(t: &dyn Tree, root: &Node) -> Result<Option<Node>, String> {
    let mut queue = std::collections::VecDeque::from([root.clone()]);
    let mut seen = 0;
    while let Some(n) = queue.pop_front() {
        seen += 1;
        if seen > MAX_NODES {
            return Err(format!("more than {MAX_NODES} accessibles under the app"));
        }
        if t.role(&n)? == ROLE_DIALOG {
            return Ok(Some(n));
        }
        queue.extend(t.children(&n)?);
    }
    Ok(None)
}

/// The dialog's sections in order.
pub(crate) fn read_dialog(t: &dyn Tree, dialog: &Node) -> Result<Vec<ShownSection>, String> {
    let mut sections = Vec::new();
    // Depth first, with the name of the nearest GROUPING above each node.
    let mut stack = vec![(dialog.clone(), String::new())];
    let mut seen = 0;
    while let Some((n, group)) = stack.pop() {
        seen += 1;
        if seen > MAX_NODES {
            return Err(format!("more than {MAX_NODES} accessibles in the dialog"));
        }
        let role = t.role(&n)?;
        if role == ROLE_LIST {
            let mut items = Vec::new();
            for (i, item) in t.children(&n)?.iter().enumerate() {
                let at = format!("section {} item {}", sections.len() + 1, i + 1);
                items.push(read_item(t, item).map_err(|e| format!("{at}: {e}"))?);
            }
            sections.push(ShownSection {
                title: group,
                items,
            });
            continue;
        }
        let group = if role == ROLE_GROUPING {
            t.name(&n)?
        } else {
            group
        };
        let mut kids = t.children(&n)?;
        kids.reverse();
        stack.extend(kids.into_iter().map(|k| (k, group.clone())));
    }
    Ok(sections)
}

fn read_item(t: &dyn Tree, item: &Node) -> Result<ShownItem, String> {
    let shape = || "not a shortcuts item (LIST_ITEM > GROUPING > [title, LABEL])".to_string();
    if t.role(item)? != ROLE_LIST_ITEM {
        return Err(shape());
    }
    let [row] = t.children(item)?.try_into().map_err(|_| shape())?;
    if t.role(&row)? != ROLE_GROUPING {
        return Err(shape());
    }
    let [title_box, accel] = t.children(&row)?.try_into().map_err(|_| shape())?;
    if t.role(&accel)? != ROLE_LABEL {
        return Err(shape());
    }
    let title = first_label(t, &title_box)?.ok_or_else(shape)?;
    let mut alternatives = 0;
    for k in t.children(&accel)? {
        if t.role(&k)? != ROLE_LABEL {
            alternatives += 1;
        }
    }
    Ok(ShownItem {
        title: t.name(&title)?,
        label: t.name(&accel)?,
        alternatives,
    })
}

/// The first LABEL at or under `node`, depth first.
fn first_label(t: &dyn Tree, node: &Node) -> Result<Option<Node>, String> {
    let mut stack = vec![node.clone()];
    let mut seen = 0;
    while let Some(n) = stack.pop() {
        seen += 1;
        if seen > MAX_NODES {
            return Err("too many accessibles in an item".into());
        }
        if t.role(&n)? == ROLE_LABEL {
            return Ok(Some(n));
        }
        let mut kids = t.children(&n)?;
        kids.reverse();
        stack.extend(kids);
    }
    Ok(None)
}
