//! FictionBook (FB2) to XHTML conversion for the fumi reader.
//!
//! [`parse`] reads an FB2 document into a [`Fb2Book`]: its metadata, one
//! XHTML body fragment per top-level `<section>` of the main body (the note
//! bodies follow, one section each), a nested table of contents and the
//! embedded images. [`section_document`] wraps a section in a complete XHTML
//! document, and [`to_epub`] packs the whole book as an EPUB 3. Links
//! between sections and to notes point at `fumi-section-{n}.xhtml#id`;
//! images at `fb2/{binary id}`.

#![forbid(unsafe_code)]

mod base64;
mod epub;
mod tree;

pub use epub::to_epub;

use tree::{Element, Node};

/// Path prefix of embedded images (`fb2/{binary id}`).
pub const BINARY_PREFIX: &str = "fb2/";

/// An FB2 book converted to XHTML sections.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fb2Book {
    /// `<book-title>`.
    pub title: String,
    /// Authors' names (`first middle last`, or the nickname).
    pub authors: Vec<String>,
    /// `<lang>`, a language code such as `ru`.
    pub language: String,
    /// `<document-info><id>`, when present.
    pub id: String,
    /// Binary id of the cover image, when the book names one.
    pub cover: Option<String>,
    /// XHTML body fragments, in reading order.
    pub sections: Vec<String>,
    /// Table of contents: titled sections, nested.
    pub toc: Vec<TocEntry>,
    /// Embedded files (`<binary>`), decoded.
    pub binaries: Vec<Binary>,
}

/// A table of contents entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TocEntry {
    /// Title text.
    pub text: String,
    /// Index into [`Fb2Book::sections`].
    pub section: usize,
    /// Id of the heading's `<section>` element in that section.
    pub id: String,
    /// Nested sections.
    pub children: Vec<TocEntry>,
}

/// An embedded file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Binary {
    /// `id` attribute, referenced as `#id` by `<image l:href>`.
    pub id: String,
    /// `content-type`, such as `image/jpeg`.
    pub content_type: String,
    /// Decoded bytes.
    pub data: Vec<u8>,
}

impl Fb2Book {
    /// The embedded file at `path` (`fb2/{id}`).
    pub fn binary(&self, path: &str) -> Option<&Binary> {
        let id = path.strip_prefix(BINARY_PREFIX)?;
        self.binaries.iter().find(|b| b.id == id)
    }
}

/// Error parsing an FB2 document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The XML is malformed.
    Xml(String),
    /// The root element is not `<FictionBook>`.
    NotFictionBook,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Xml(e) => write!(f, "malformed FB2: {e}"),
            Error::NotFictionBook => f.write_str("not a FictionBook document"),
        }
    }
}

impl std::error::Error for Error {}

/// Whether `bytes` look like an FB2 document (`<FictionBook` near the start).
pub fn is_fb2(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(2048)]
        .windows(12)
        .any(|w| w == b"<FictionBook")
}

/// The encoding named in the XML declaration (`windows-1251`, say), if any.
pub fn declared_encoding(bytes: &[u8]) -> Option<String> {
    let head = &bytes[..bytes.len().min(256)];
    let end = head.windows(2).position(|w| w == b"?>")?;
    let decl = std::str::from_utf8(&head[..end]).ok()?;
    let rest = &decl[decl.find("encoding")? + 8..];
    let rest = rest.trim_start().strip_prefix('=')?.trim_start();
    let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let value = &rest[1..];
    Some(value[..value.find(quote)?].to_owned())
}

/// Parses an FB2 document.
pub fn parse(xml: &str) -> Result<Fb2Book, Error> {
    let root = tree::parse(xml).map_err(Error::Xml)?;
    if root.name != "FictionBook" {
        return Err(Error::NotFictionBook);
    }
    let mut book = Fb2Book::default();
    if let Some(info) = root
        .child("description")
        .and_then(|d| d.child("title-info"))
    {
        book.title = info.child("book-title").map(text_of).unwrap_or_default();
        book.authors = info
            .children_named("author")
            .map(author_name)
            .filter(|a| !a.is_empty())
            .collect();
        book.language = info.child("lang").map(text_of).unwrap_or_default();
        book.cover = info
            .child("coverpage")
            .and_then(|c| c.child("image"))
            .and_then(|i| i.attr("href"))
            .and_then(|h| h.strip_prefix('#'))
            .map(str::to_owned);
    }
    if let Some(id) = root
        .child("description")
        .and_then(|d| d.child("document-info"))
        .and_then(|d| d.child("id"))
    {
        book.id = text_of(id);
    }
    for b in root.children_named("binary") {
        let (Some(id), Some(data)) = (b.attr("id"), base64::decode(&text_of(b))) else {
            continue;
        };
        book.binaries.push(Binary {
            id: id.to_owned(),
            content_type: b.attr("content-type").unwrap_or_default().to_owned(),
            data,
        });
    }

    let mut w = Writer::default();
    let bodies: Vec<&Element> = root.children_named("body").collect();
    let main = bodies
        .iter()
        .position(|b| {
            b.attr("name")
                .is_none_or(|n| n != "notes" && n != "comments")
        })
        .unwrap_or(0);
    if let Some(body) = bodies.get(main) {
        w.main_body(body, book.cover.as_deref());
    }
    for (i, body) in bodies.iter().enumerate() {
        if i != main {
            w.side_body(body);
        }
    }
    if w.sections.is_empty() {
        w.sections.push(String::new());
    }
    book.sections = w.finish();
    book.toc = w.toc;
    Ok(book)
}

/// A complete XHTML document for section `index`.
pub fn section_document(book: &Fb2Book, index: usize) -> String {
    let body = book.sections.get(index).map_or("", String::as_str);
    let mut out = String::with_capacity(body.len() + 1024);
    out.push_str(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\"",
    );
    if !book.language.is_empty() {
        out.push_str(" xml:lang=\"");
        escape(&mut out, &book.language);
        out.push_str("\" lang=\"");
        escape(&mut out, &book.language);
        out.push('"');
    }
    out.push_str(">\n<head>\n<meta charset=\"UTF-8\" />\n<title>");
    escape(&mut out, &book.title);
    out.push_str("</title>\n<style>\n");
    out.push_str(STYLESHEET);
    out.push_str("</style>\n</head>\n<body>\n");
    out.push_str(body);
    out.push_str("\n</body>\n</html>\n");
    out
}

const STYLESHEET: &str = "\
h1, h2, h3, h4, h5, h6 { text-align: center; }
.subtitle { text-align: center; font-weight: bold; }
.epigraph { margin-inline-start: 30%; font-style: italic; }
.text-author { text-align: end; font-style: italic; }
.poem { margin: 1em 0 1em 2em; }
.stanza { margin-block: 0.8em; }
.stanza p { margin: 0; text-indent: 0; }
.empty-line { margin: 0; }
.image { text-align: center; }
.image img { max-width: 100%; max-height: 95vh; }
.cover img { max-height: 95vh; }
.notes > section { margin-block: 0.8em; }
";

/// Builds the sections. Links to ids are written as `\u{1}id\u{2}` and
/// resolved in [`Writer::finish`], once every id's section is known.
#[derive(Default)]
struct Writer {
    sections: Vec<String>,
    toc: Vec<TocEntry>,
    /// Each emitted id and the section holding it.
    ids: Vec<(String, usize)>,
    generated: usize,
}

impl Writer {
    fn out(&mut self) -> &mut String {
        if self.sections.is_empty() {
            self.sections.push(String::new());
        }
        self.sections.last_mut().expect("a section")
    }

    fn current(&self) -> usize {
        self.sections.len().saturating_sub(1)
    }

    fn main_body(&mut self, body: &Element, cover: Option<&str>) {
        // What precedes the first section (cover, the body's title,
        // epigraphs) is a document of its own; so is each top-level section.
        if let Some(id) = cover {
            let out = self.out();
            out.push_str("<div class=\"image cover\"><img src=\"");
            escape(out, BINARY_PREFIX);
            escape(out, id);
            out.push_str("\" alt=\"\" /></div>\n");
        }
        for node in &body.children {
            let Node::Element(e) = node else { continue };
            match e.name.as_str() {
                "section" => {
                    if self.sections.last().is_none_or(|s| !s.is_empty()) {
                        self.sections.push(String::new());
                    }
                    let entries = self.section(e, 1);
                    self.toc.extend(entries);
                }
                "title" => self.title(e, 1),
                _ => self.block(e, 1),
            }
        }
    }

    fn side_body(&mut self, body: &Element) {
        self.sections.push(String::new());
        let section = self.current();
        let class = body.attr("name").unwrap_or("notes");
        let label = body
            .child("title")
            .map(text_of)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| class.to_owned());
        let id = self.fresh_id();
        let out = self.out();
        out.push_str("<div class=\"");
        escape(out, class);
        out.push_str("\" id=\"");
        escape(out, &id);
        out.push_str("\">\n");
        self.ids.push((id.clone(), section));
        for node in &body.children {
            let Node::Element(e) = node else { continue };
            match e.name.as_str() {
                "title" => self.title(e, 1),
                // Notes are not listed one by one in the contents.
                "section" => drop(self.section(e, 2)),
                _ => self.block(e, 1),
            }
        }
        self.out().push_str("</div>\n");
        self.toc.push(TocEntry {
            text: label,
            section,
            id,
            children: Vec::new(),
        });
    }

    fn fresh_id(&mut self) -> String {
        self.generated += 1;
        format!("fumi-fb2-{}", self.generated)
    }

    /// Writes a `<section>` at heading `depth`; returns its contents entry
    /// when it has a title, else its subsections' entries.
    fn section(&mut self, e: &Element, depth: usize) -> Vec<TocEntry> {
        let id = e
            .attr("id")
            .map(str::to_owned)
            .unwrap_or_else(|| self.fresh_id());
        let section = self.current();
        self.ids.push((id.clone(), section));
        let out = self.out();
        out.push_str("<section id=\"");
        escape(out, &id);
        out.push_str("\">\n");
        let mut children = Vec::new();
        let mut title = None;
        for node in &e.children {
            match node {
                Node::Element(c) => match c.name.as_str() {
                    "title" => {
                        title = Some(text_of(c));
                        self.title(c, depth + 1);
                    }
                    "section" => {
                        let entries = self.section(c, depth + 1);
                        children.extend(entries);
                    }
                    _ => self.block(c, depth + 1),
                },
                Node::Text(t) if !t.trim().is_empty() => {
                    let out = self.out();
                    out.push_str("<p>");
                    escape(out, t.trim());
                    out.push_str("</p>\n");
                }
                Node::Text(_) => {}
            }
        }
        self.out().push_str("</section>\n");
        match title.filter(|t| !t.is_empty()) {
            Some(text) => vec![TocEntry {
                text,
                section,
                id,
                children,
            }],
            None => children,
        }
    }

    /// A `<title>` as a heading: its paragraphs joined by line breaks.
    fn title(&mut self, e: &Element, depth: usize) {
        let h = depth.clamp(1, 6);
        let out = self.out();
        out.push_str(&format!("<h{h}"));
        out.push_str(" class=\"title\">");
        let mut first = true;
        for node in &e.children {
            match node {
                Node::Element(p) if p.name == "p" => {
                    if !first {
                        self.out().push_str("<br />");
                    }
                    first = false;
                    self.inline_children(p);
                }
                Node::Element(_) => {}
                Node::Text(t) => escape(self.out(), t.trim()),
            }
        }
        self.out().push_str(&format!("</h{h}>\n"));
    }

    fn open(&mut self, tag: &str, class: Option<&str>, e: &Element) {
        let id = e.attr("id").map(str::to_owned);
        if let Some(id) = &id {
            let section = self.current();
            self.ids.push((id.clone(), section));
        }
        let out = self.out();
        out.push('<');
        out.push_str(tag);
        if let Some(class) = class {
            out.push_str(" class=\"");
            out.push_str(class);
            out.push('"');
        }
        if let Some(id) = &id {
            out.push_str(" id=\"");
            escape(out, id);
            out.push('"');
        }
        for name in ["colspan", "rowspan", "align"] {
            if let Some(v) = e.attr(name) {
                out.push(' ');
                out.push_str(name);
                out.push_str("=\"");
                escape(out, v);
                out.push('"');
            }
        }
        out.push('>');
    }

    /// A block-level element.
    fn block(&mut self, e: &Element, depth: usize) {
        let (tag, class) = match e.name.as_str() {
            "p" => ("p", None),
            "v" => ("p", Some("v")),
            "subtitle" => ("p", Some("subtitle")),
            "text-author" => ("p", Some("text-author")),
            "date" => ("p", Some("date")),
            "empty-line" => {
                self.out().push_str("<p class=\"empty-line\"><br /></p>\n");
                return;
            }
            "image" => {
                self.out().push_str("<div class=\"image\">");
                self.image(e);
                self.out().push_str("</div>\n");
                return;
            }
            "section" => {
                drop(self.section(e, depth));
                return;
            }
            "title" => {
                self.title(e, depth);
                return;
            }
            "table" => ("table", None),
            "tr" => ("tr", None),
            "th" => ("th", None),
            "td" => ("td", None),
            "poem" => ("div", Some("poem")),
            "stanza" => ("div", Some("stanza")),
            "epigraph" => ("blockquote", Some("epigraph")),
            "cite" => ("blockquote", Some("cite")),
            "annotation" => ("div", Some("annotation")),
            _ => ("div", None),
        };
        self.open(tag, class, e);
        if matches!(tag, "p" | "th" | "td") {
            self.inline_children(e);
        } else {
            self.out().push('\n');
            for node in &e.children {
                match node {
                    Node::Element(c) => self.block(c, depth),
                    Node::Text(t) if !t.trim().is_empty() => escape(self.out(), t.trim()),
                    Node::Text(_) => {}
                }
            }
        }
        let out = self.out();
        out.push_str("</");
        out.push_str(tag);
        out.push_str(">\n");
    }

    fn inline_children(&mut self, e: &Element) {
        for node in &e.children {
            match node {
                Node::Text(t) => escape(self.out(), t),
                Node::Element(c) => self.inline(c),
            }
        }
    }

    fn inline(&mut self, e: &Element) {
        let tag = match e.name.as_str() {
            "emphasis" => "em",
            "strong" => "strong",
            "strikethrough" => "s",
            "sub" => "sub",
            "sup" => "sup",
            "code" => "code",
            "image" => {
                self.image(e);
                return;
            }
            "a" => {
                self.link(e);
                return;
            }
            _ => "span",
        };
        self.open(tag, None, e);
        self.inline_children(e);
        let out = self.out();
        out.push_str("</");
        out.push_str(tag);
        out.push('>');
    }

    fn link(&mut self, e: &Element) {
        let href = e.attr("href").unwrap_or_default();
        let note = e.attr("type") == Some("note");
        let out = self.out();
        if note {
            out.push_str("<sup>");
        }
        out.push_str("<a href=\"");
        match href.strip_prefix('#') {
            Some(id) => {
                out.push('\u{1}');
                escape(out, id);
                out.push('\u{2}');
            }
            None => escape(out, href),
        }
        out.push('"');
        if note {
            out.push_str(" role=\"doc-noteref\"");
        }
        out.push('>');
        self.inline_children(e);
        let out = self.out();
        out.push_str("</a>");
        if note {
            out.push_str("</sup>");
        }
    }

    fn image(&mut self, e: &Element) {
        let Some(id) = e.attr("href").and_then(|h| h.strip_prefix('#')) else {
            return;
        };
        let out = self.out();
        out.push_str("<img src=\"");
        escape(out, BINARY_PREFIX);
        escape(out, id);
        out.push_str("\" alt=\"");
        escape(out, e.attr("alt").or(e.attr("title")).unwrap_or_default());
        out.push_str("\" />");
    }

    /// Resolves `\u{1}id\u{2}` links to `fumi-section-{n}.xhtml#id`.
    fn finish(&mut self) -> Vec<String> {
        self.ids.sort_unstable();
        let ids = &self.ids;
        let find = |key: &str| {
            ids.binary_search_by(|(id, _)| id.as_str().cmp(key))
                .ok()
                .map(|i| ids[i].1)
        };
        self.sections
            .iter()
            .map(|s| {
                if !s.contains('\u{1}') {
                    return s.clone();
                }
                let mut out = String::with_capacity(s.len() + 64);
                let mut rest = s.as_str();
                while let Some(a) = rest.find('\u{1}') {
                    out.push_str(&rest[..a]);
                    let after = &rest[a + 1..];
                    let b = after.find('\u{2}').unwrap_or(after.len());
                    let id = &after[..b];
                    let key = id.replace("&amp;", "&").replace("&quot;", "\"");
                    match find(&key) {
                        Some(n) => out.push_str(&format!("fumi-section-{n}.xhtml#{id}")),
                        None => {
                            out.push('#');
                            out.push_str(id);
                        }
                    }
                    rest = after.get(b + 1..).unwrap_or("");
                }
                out.push_str(rest);
                out
            })
            .collect()
    }
}

fn author_name(a: &Element) -> String {
    let parts: Vec<String> = ["first-name", "middle-name", "last-name"]
        .iter()
        .filter_map(|n| a.child(n).map(text_of))
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        a.child("nickname").map(text_of).unwrap_or_default()
    } else {
        parts.join(" ")
    }
}

/// All text inside an element, whitespace collapsed.
fn text_of(e: &Element) -> String {
    fn walk(e: &Element, out: &mut String) {
        for n in &e.children {
            match n {
                Node::Text(t) => {
                    out.push_str(t);
                    out.push(' ');
                }
                Node::Element(c) => walk(c, out),
            }
        }
    }
    let mut raw = String::new();
    walk(e, &mut raw);
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Escapes text for XHTML content and attribute values.
pub(crate) fn escape(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests;
