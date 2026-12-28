//! Hangul (HWPX, the XML form of HWP 5) documents to EPUB.

use std::collections::HashMap;

use fumi_core::xml::tree::{self, Element, Node};
use fumi_core::zip::ZipArchive;

use crate::Error;
use crate::builder::{Builder, Format, esc, is_web_image, strip_tags};

/// How deeply tables and text boxes may nest.
const MAX_DEPTH: usize = 8;

fn read_xml(zip: &ZipArchive<&[u8]>, path: &str) -> Option<Element> {
    let bytes = zip.read(path).ok()?;
    tree::parse(&String::from_utf8_lossy(&bytes)).ok()
}

/// Whether a ZIP is a HWPX document.
#[must_use]
pub fn is_hwpx(zip: &ZipArchive<&[u8]>) -> bool {
    zip.read("mimetype")
        .is_ok_and(|m| m.starts_with(b"application/hwp+zip"))
}

/// Every descendant of `e` named `name`.
fn all<'a>(e: &'a Element, name: &str, out: &mut Vec<&'a Element>) {
    for c in e.elements() {
        if c.name == name {
            out.push(c);
        }
        all(c, name, out);
    }
}

fn num(e: &Element, name: &str) -> usize {
    e.attr(name).and_then(|v| v.parse().ok()).unwrap_or(0)
}

enum Piece {
    Text(String),
    Block(String),
}

struct Ctx<'a> {
    zip: &'a ZipArchive<&'a [u8]>,
    /// Character shape id → its formatting.
    shapes: HashMap<String, Format>,
    /// Style id → heading level.
    styles: HashMap<String, u8>,
    /// Manifest item id → path in the ZIP.
    items: HashMap<String, String>,
    notes: usize,
}

impl Ctx<'_> {
    fn read_header(&mut self, head: &Element) {
        let mut found = Vec::new();
        all(head, "charPr", &mut found);
        for c in found {
            let has = |n: &str| c.child(n).is_some();
            let on = |n: &str, key: &str| {
                c.child(n)
                    .and_then(|u| u.attr(key))
                    .is_some_and(|v| v != "NONE")
            };
            self.shapes.insert(
                c.attr("id").unwrap_or_default().to_owned(),
                Format {
                    bold: has("bold"),
                    italic: has("italic"),
                    underline: on("underline", "type"),
                    strike: on("strikeout", "shape"),
                    sup: has("supscript"),
                    sub: has("subscript"),
                },
            );
        }
        let mut found = Vec::new();
        all(head, "style", &mut found);
        for s in found {
            let level = [("name", "개요"), ("engName", "Outline")]
                .iter()
                .find_map(|(attr, prefix)| {
                    s.attr(attr)?
                        .strip_prefix(prefix)?
                        .trim()
                        .parse::<u8>()
                        .ok()
                })
                .unwrap_or(0);
            self.styles
                .insert(s.attr("id").unwrap_or_default().to_owned(), level.min(6));
        }
    }

    fn paragraphs(
        &mut self,
        b: &mut Builder,
        parent: &Element,
        depth: usize,
        mut out: Option<&mut String>,
    ) {
        for p in parent.elements().filter(|e| e.name == "p") {
            let level = p
                .attr("styleIDRef")
                .and_then(|s| self.styles.get(s))
                .copied()
                .unwrap_or(0);
            let pieces = self.paragraph(b, p, depth);
            if let Some(out) = out.as_deref_mut() {
                for piece in pieces {
                    match piece {
                        Piece::Text(t) => out.push_str(&format!("<p>{t}</p>")),
                        Piece::Block(h) => out.push_str(&h),
                    }
                }
                continue;
            }
            if p.attr("pageBreak") == Some("1") {
                b.page_break();
            }
            for piece in pieces {
                match piece {
                    Piece::Text(t) if level > 0 => {
                        let label = strip_tags(&t);
                        b.heading(level, &t, &label);
                    }
                    Piece::Text(t) => b.block(&format!("<p>{t}</p>")),
                    Piece::Block(h) => b.block(&h),
                }
            }
        }
    }

    fn paragraph(&mut self, b: &mut Builder, p: &Element, depth: usize) -> Vec<Piece> {
        let mut pieces = Vec::new();
        let mut line = String::new();
        for run in p.elements().filter(|e| e.name == "run") {
            let format = run
                .attr("charPrIDRef")
                .and_then(|s| self.shapes.get(s))
                .copied()
                .unwrap_or_default();
            let mut text = String::new();
            for c in run.elements() {
                match c.name.as_str() {
                    "t" => self.text(b, c, &mut text),
                    "footNote" | "endNote" => {
                        if let Some(list) = c.child("subList")
                            && depth < MAX_DEPTH
                        {
                            let mut body = String::new();
                            self.paragraphs(b, list, depth + 1, Some(&mut body));
                            self.notes += 1;
                            let n = self.notes;
                            text.push_str(&b.note(&format!("fn{n}"), &n.to_string(), &body));
                        }
                    }
                    "equation" => {
                        let script = c.child("script").map(Element::text).unwrap_or_default();
                        text.push_str(&format!("<code class=\"equation\">{}</code>", esc(&script)));
                    }
                    "ctrl" | "secPr" => {}
                    _ => {
                        let block = self.object(b, c, depth);
                        if !block.is_empty() {
                            line.push_str(&format.wrap(&text));
                            text.clear();
                            if !line.trim().is_empty() {
                                pieces.push(Piece::Text(std::mem::take(&mut line)));
                            }
                            line.clear();
                            pieces.push(Piece::Block(block));
                        }
                    }
                }
            }
            line.push_str(&format.wrap(&text));
        }
        if !line.trim().is_empty() {
            pieces.push(Piece::Text(line));
        }
        pieces
    }

    fn text(&mut self, b: &mut Builder, t: &Element, out: &mut String) {
        for n in &t.children {
            match n {
                Node::Text(s) => {
                    b.plain.push_str(s);
                    out.push_str(&esc(s));
                }
                Node::Element(c) => match c.name.as_str() {
                    "lineBreak" => out.push_str("<br/>"),
                    "tab" => out.push('\u{3000}'),
                    "nbSpace" | "fwSpace" => out.push('\u{a0}'),
                    "hyphen" => out.push('-'),
                    _ => self.text(b, c, out),
                },
            }
        }
    }

    /// A table, picture or drawing object as a block.
    fn object(&mut self, b: &mut Builder, e: &Element, depth: usize) -> String {
        if depth >= MAX_DEPTH {
            return String::new();
        }
        if e.name == "tbl" {
            return self.table(b, e, depth);
        }
        let mut out = String::new();
        let mut images = Vec::new();
        all(e, "img", &mut images);
        for img in images {
            if let Some(src) = img
                .attr("binaryItemIDRef")
                .and_then(|id| self.picture(b, id))
            {
                out.push_str(&format!("<img src=\"{src}\" alt=\"\"/>"));
            }
        }
        let mut lists = Vec::new();
        all(e, "subList", &mut lists);
        for list in lists {
            self.paragraphs(b, list, depth + 1, Some(&mut out));
        }
        out
    }

    fn table(&mut self, b: &mut Builder, t: &Element, depth: usize) -> String {
        let mut html = String::from("<table>");
        for tr in t.elements().filter(|e| e.name == "tr") {
            html.push_str("<tr>");
            for tc in tr.elements().filter(|e| e.name == "tc") {
                html.push_str("<td");
                if let Some(span) = tc.child("cellSpan") {
                    let (cols, rows) = (num(span, "colSpan"), num(span, "rowSpan"));
                    if cols > 1 {
                        html.push_str(&format!(" colspan=\"{}\"", cols.min(256)));
                    }
                    if rows > 1 {
                        html.push_str(&format!(" rowspan=\"{}\"", rows.min(1024)));
                    }
                }
                html.push('>');
                if let Some(list) = tc.child("subList") {
                    let mut body = String::new();
                    self.paragraphs(b, list, depth + 1, Some(&mut body));
                    html.push_str(&body);
                }
                html.push_str("</td>");
            }
            html.push_str("</tr>");
        }
        html.push_str("</table>");
        html
    }

    fn picture(&mut self, b: &mut Builder, id: &str) -> Option<String> {
        let path = self.items.get(id)?;
        if !is_web_image(path) {
            return None;
        }
        let data = self.zip.read(path).ok()?.into_owned();
        let name = path.rsplit('/').next().unwrap_or(path);
        Some(b.resource(&format!("images/{}", name.to_ascii_lowercase()), data))
    }
}

/// Converts a HWPX document to an EPUB 3.
pub fn hwpx_to_epub(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let zip = ZipArchive::new(bytes).map_err(|e| Error::Archive(e.to_string()))?;
    let mut ctx = Ctx {
        zip: &zip,
        shapes: HashMap::new(),
        styles: HashMap::new(),
        items: HashMap::new(),
        notes: 0,
    };
    let mut b = Builder::default();
    if let Some(package) = read_xml(&zip, "Contents/content.hpf") {
        if let Some(meta) = package.child("metadata") {
            for m in meta.elements() {
                let text = m.text().trim().to_owned();
                if text.is_empty() {
                    continue;
                }
                match (m.name.as_str(), m.attr("name")) {
                    ("title", _) => b.title = text,
                    ("language", _) => b.language = text,
                    ("meta", Some("creator")) => b.authors.push(text),
                    _ => {}
                }
            }
        }
        if let Some(manifest) = package.child("manifest") {
            for item in manifest.elements() {
                if let (Some(id), Some(href)) = (item.attr("id"), item.attr("href")) {
                    ctx.items.insert(id.to_owned(), href.to_owned());
                }
            }
        }
    }
    if let Some(head) = read_xml(&zip, "Contents/header.xml") {
        ctx.read_header(&head);
    }
    let mut sections = 0;
    while let Some(section) = read_xml(&zip, &format!("Contents/section{sections}.xml")) {
        ctx.paragraphs(&mut b, &section, 0, None);
        b.page_break();
        sections += 1;
    }
    if sections == 0 {
        return Err(Error::Missing("Contents/section0.xml"));
    }
    Ok(b.finish().to_epub())
}
