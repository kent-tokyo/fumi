//! A small element tree read with quick-xml. Names are local (namespace
//! prefixes such as `l:` in `l:href` dropped).

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

#[derive(Debug, Default)]
/// An element with its attributes and children.
pub struct Element {
    /// Local name.
    pub name: String,
    /// Attributes by local name.
    pub attrs: Vec<(String, String)>,
    /// Elements and text, in document order.
    pub children: Vec<Node>,
}

#[derive(Debug)]
/// A child of an element.
pub enum Node {
    /// An element.
    Element(Element),
    /// A run of text.
    Text(String),
}

impl Element {
    /// The value of an attribute.
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// The first child element named `name`.
    pub fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find_map(|n| match n {
            Node::Element(e) if e.name == name => Some(e),
            _ => None,
        })
    }
}

fn local(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_owned()
}

fn element(e: &BytesStart<'_>) -> Element {
    let attrs = e
        .attributes()
        .flatten()
        .map(|a| {
            let value = a
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map(|v| v.into_owned())
                .unwrap_or_default();
            (local(a.key.into_inner()), value)
        })
        .collect();
    Element {
        name: local(e.name().into_inner()),
        attrs,
        children: Vec::new(),
    }
}

fn push_text(stack: &mut [Element], text: &str) {
    let Some(top) = stack.last_mut() else { return };
    if let Some(Node::Text(t)) = top.children.last_mut() {
        t.push_str(text);
    } else {
        top.children.push(Node::Text(text.to_owned()));
    }
}

/// Walking the tree recurses, so deeper documents are refused.
const MAX_DEPTH: usize = 256;

/// Parses a document and returns its root element.
pub fn parse(xml: &str) -> Result<Element, String> {
    let mut r = Reader::from_str(xml);
    r.config_mut().check_end_names = false;
    let mut stack: Vec<Element> = Vec::new();
    let mut root = None;
    let close = |stack: &mut Vec<Element>, root: &mut Option<Element>| {
        if let Some(done) = stack.pop() {
            match stack.last_mut() {
                Some(parent) => parent.children.push(Node::Element(done)),
                None => *root = Some(done),
            }
        }
    };
    loop {
        match r.read_event() {
            Ok(Event::Start(_) | Event::Empty(_)) if stack.len() >= MAX_DEPTH => {
                return Err("elements are nested too deeply".to_owned());
            }
            Ok(Event::Start(e)) => stack.push(element(&e)),
            Ok(Event::Empty(e)) => {
                stack.push(element(&e));
                close(&mut stack, &mut root);
            }
            Ok(Event::End(_)) => close(&mut stack, &mut root),
            Ok(Event::Text(t)) => push_text(&mut stack, &t.xml10_content()),
            Ok(Event::CData(t)) => push_text(&mut stack, &t.xml10_content()),
            Ok(Event::GeneralRef(g)) => {
                let mut s = String::new();
                if let Ok(Some(c)) = g.resolve_char_ref() {
                    s.push(c);
                } else {
                    match g.xml10_content().as_ref() {
                        "amp" => s.push('&'),
                        "lt" => s.push('<'),
                        "gt" => s.push('>'),
                        "quot" => s.push('"'),
                        "apos" => s.push('\''),
                        "nbsp" => s.push('\u{a0}'),
                        _ => {}
                    }
                }
                push_text(&mut stack, &s);
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => {
                // Keep what was read from a truncated or slightly broken file.
                if stack.is_empty() && root.is_none() {
                    return Err(e.to_string());
                }
                break;
            }
        }
        if root.is_some() {
            break;
        }
    }
    while !stack.is_empty() {
        close(&mut stack, &mut root);
    }
    root.ok_or_else(|| "no root element".to_owned())
}

impl Element {
    /// The child elements named `name`.
    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.elements().filter(move |e| e.name == name)
    }

    /// All text below the element, in document order.
    pub fn text(&self) -> String {
        let mut out = String::new();
        self.text_into(&mut out);
        out
    }

    fn text_into(&self, out: &mut String) {
        for n in &self.children {
            match n {
                Node::Text(t) => out.push_str(t),
                Node::Element(e) => e.text_into(out),
            }
        }
    }

    /// The child elements.
    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            Node::Text(_) => None,
        })
    }

    /// The first descendant element named `name` (depth first).
    pub fn find(&self, name: &str) -> Option<&Element> {
        for e in self.elements() {
            if e.name == name {
                return Some(e);
            }
            if let Some(f) = e.find(name) {
                return Some(f);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_documents_are_refused() {
        assert!(parse(&"<a>".repeat(100_000)).is_err());
        assert!(parse(&format!("{}{}", "<a>".repeat(200), "</a>".repeat(200))).is_ok());
    }
}
