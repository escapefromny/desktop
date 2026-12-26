//! A small, strict XML reader for GtkBuilder files.
//!
//! It builds a tree of elements and text, decodes the five predefined
//! entities and character references, keeps CDATA as text, and skips
//! comments, processing instructions and a DOCTYPE. Anything malformed is
//! an error (never a panic), as GLib's GMarkup would refuse it too.
//! Nesting is bounded so hostile input cannot exhaust the stack of later
//! recursive walks.

/// Deepest element nesting accepted.
pub const MAX_DEPTH: usize = 256;
/// Most attributes on one element (GtkBuilder uses a handful).
pub const MAX_ATTRS: usize = 256;

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Element(Element),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XmlError {
    pub offset: usize,
    pub message: &'static str,
}

impl std::fmt::Display for XmlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at byte {}", self.message, self.offset)
    }
}

impl Element {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    /// Direct child elements, in document order.
    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            Node::Text(_) => None,
        })
    }

    /// The concatenated direct text content.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for n in &self.children {
            if let Node::Text(t) = n {
                out.push_str(t);
            }
        }
        out
    }

    /// Every descendant element (not self) in document order, depth first.
    pub fn descendants(&self) -> Vec<&Element> {
        let mut out = Vec::new();
        let mut stack: Vec<&Element> = self.elements().collect();
        stack.reverse();
        while let Some(e) = stack.pop() {
            out.push(e);
            let mut kids: Vec<&Element> = e.elements().collect();
            kids.reverse();
            stack.extend(kids);
        }
        out
    }
}

fn err<T>(offset: usize, message: &'static str) -> Result<T, XmlError> {
    Err(XmlError { offset, message })
}

fn find(hay: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    if from > hay.len() {
        return None;
    }
    memchr::memmem::find(&hay[from..], needle).map(|i| i + from)
}

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}

fn is_name_byte(b: u8) -> bool {
    !is_space(b) && !matches!(b, b'<' | b'>' | b'=' | b'/' | b'"' | b'\'' | b'&')
}

/// Decode entity and character references in `raw` (at `base` in the input).
pub fn decode_entities(raw: &str, base: usize) -> Result<String, XmlError> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    let mut at = base;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let semi = match after.find(';') {
            Some(s) if s <= 12 => s,
            _ => return err(at + amp, "unterminated entity"),
        };
        let name = &after[..semi];
        let ch = match name {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let code = if let Some(hex) = name.strip_prefix("#x").or(name.strip_prefix("#X")) {
                    u32::from_str_radix(hex, 16).ok()
                } else if let Some(dec) = name.strip_prefix('#') {
                    dec.parse::<u32>().ok()
                } else {
                    None
                };
                match code.and_then(char::from_u32).filter(|c| *c != '\0') {
                    Some(c) => c,
                    None => return err(at + amp, "unknown entity"),
                }
            }
        };
        out.push(ch);
        let consumed = amp + 1 + semi + 1;
        at += consumed;
        rest = &rest[consumed..];
    }
    out.push_str(rest);
    Ok(out)
}

fn push_text(stack: &mut [Element], text: String, at: usize) -> Result<(), XmlError> {
    match stack.last_mut() {
        Some(top) => {
            if let Some(Node::Text(prev)) = top.children.last_mut() {
                prev.push_str(&text);
            } else {
                top.children.push(Node::Text(text));
            }
            Ok(())
        }
        None if text.chars().all(char::is_whitespace) => Ok(()),
        None => err(at, "text outside the root element"),
    }
}

/// Parse a whole document and return its root element.
pub fn parse(input: &str) -> Result<Element, XmlError> {
    let b = input.as_bytes();
    let mut pos = 0;
    let mut stack: Vec<Element> = Vec::new();
    let mut root: Option<Element> = None;
    while pos < b.len() {
        if b[pos] != b'<' {
            let end = memchr::memchr(b'<', &b[pos..]).map_or(b.len(), |i| i + pos);
            let text = decode_entities(&input[pos..end], pos)?;
            push_text(&mut stack, text, pos)?;
            pos = end;
            continue;
        }
        let rest = &b[pos..];
        if rest.starts_with(b"<!--") {
            pos = find(b, pos + 4, b"-->").ok_or(XmlError { offset: pos, message: "unterminated comment" })? + 3;
        } else if rest.starts_with(b"<![CDATA[") {
            let end = find(b, pos + 9, b"]]>").ok_or(XmlError { offset: pos, message: "unterminated CDATA" })?;
            if stack.is_empty() {
                return err(pos, "CDATA outside the root element");
            }
            push_text(&mut stack, input[pos + 9..end].to_string(), pos)?;
            pos = end + 3;
        } else if rest.starts_with(b"<?") {
            pos = find(b, pos + 2, b"?>").ok_or(XmlError { offset: pos, message: "unterminated processing instruction" })? + 2;
        } else if rest.starts_with(b"<!") {
            pos = skip_declaration(b, pos)?;
        } else if rest.starts_with(b"</") {
            let end = memchr::memchr(b'>', &b[pos..]).map(|i| i + pos).ok_or(XmlError { offset: pos, message: "unterminated end tag" })?;
            let name = input[pos + 2..end].trim();
            let el = match stack.pop() {
                Some(el) if el.name == name => el,
                Some(_) => return err(pos, "mismatched end tag"),
                None => return err(pos, "end tag without start tag"),
            };
            match stack.last_mut() {
                Some(parent) => parent.children.push(Node::Element(el)),
                None => root = Some(el),
            }
            pos = end + 1;
        } else {
            if stack.is_empty() && root.is_some() {
                return err(pos, "more than one root element");
            }
            if stack.len() >= MAX_DEPTH {
                return err(pos, "elements nested too deeply");
            }
            let (el, empty, next) = parse_start_tag(input, pos)?;
            pos = next;
            if empty {
                match stack.last_mut() {
                    Some(parent) => parent.children.push(Node::Element(el)),
                    None => root = Some(el),
                }
            } else {
                stack.push(el);
            }
        }
    }
    if !stack.is_empty() {
        return err(b.len(), "unclosed element at end of input");
    }
    root.ok_or(XmlError { offset: b.len(), message: "no root element" })
}

/// Skip `<!DOCTYPE ...>`, including an internal subset in brackets.
fn skip_declaration(b: &[u8], pos: usize) -> Result<usize, XmlError> {
    let mut depth = 0usize;
    let mut i = pos + 2;
    while i < b.len() {
        match b[i] {
            b'[' => depth += 1,
            b']' => depth = depth.saturating_sub(1),
            b'>' if depth == 0 => return Ok(i + 1),
            _ => {}
        }
        i += 1;
    }
    err(pos, "unterminated declaration")
}

/// Parse `<name attr="v" ...>` or `<name .../>` at `pos`.
/// Returns the element, whether it was self-closing, and the next position.
fn parse_start_tag(input: &str, pos: usize) -> Result<(Element, bool, usize), XmlError> {
    let b = input.as_bytes();
    let mut i = pos + 1;
    let start = i;
    while i < b.len() && is_name_byte(b[i]) {
        i += 1;
    }
    if i == start {
        return err(pos, "missing element name");
    }
    let mut el = Element { name: input[start..i].to_string(), ..Default::default() };
    loop {
        while i < b.len() && is_space(b[i]) {
            i += 1;
        }
        match b.get(i) {
            None => return err(pos, "unterminated start tag"),
            Some(b'>') => return Ok((el, false, i + 1)),
            Some(b'/') if b.get(i + 1) == Some(&b'>') => return Ok((el, true, i + 2)),
            Some(_) => {}
        }
        let name_start = i;
        while i < b.len() && is_name_byte(b[i]) {
            i += 1;
        }
        if i == name_start {
            return err(i, "malformed attribute");
        }
        let name = &input[name_start..i];
        while i < b.len() && is_space(b[i]) {
            i += 1;
        }
        if b.get(i) != Some(&b'=') {
            return err(i, "attribute without a value");
        }
        i += 1;
        while i < b.len() && is_space(b[i]) {
            i += 1;
        }
        let quote = match b.get(i) {
            Some(q @ (b'"' | b'\'')) => *q,
            _ => return err(i, "attribute value not quoted"),
        };
        let vstart = i + 1;
        let vend = memchr::memchr(quote, &b[vstart..]).map(|k| k + vstart).ok_or(XmlError { offset: i, message: "unterminated attribute value" })?;
        let raw = &input[vstart..vend];
        if raw.contains('<') {
            return err(vstart, "'<' in attribute value");
        }
        if el.attrs.len() >= MAX_ATTRS {
            return err(name_start, "too many attributes");
        }
        if el.attr(name).is_some() {
            return err(name_start, "duplicate attribute");
        }
        el.attrs.push((name.to_string(), decode_entities(raw, vstart)?));
        i = vend + 1;
    }
}
