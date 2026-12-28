//! OpenDocument Text (ODT) to EPUB.

use std::collections::HashMap;

use fumi_core::zip::ZipArchive;

use crate::Error;
use crate::builder::{Builder, Format, esc, is_web_image, strip_tags};
use fumi_core::xml::tree::{self, Element, Node};

fn read_xml(zip: &ZipArchive<&[u8]>, path: &str) -> Option<Element> {
    let bytes = zip.read(path).ok()?;
    tree::parse(&String::from_utf8_lossy(&bytes)).ok()
}

/// Whether a ZIP is an OpenDocument text document.
#[must_use]
pub fn is_odt(zip: &ZipArchive<&[u8]>) -> bool {
    zip.read("mimetype")
        .is_ok_and(|m| m.starts_with(b"application/vnd.oasis.opendocument.text"))
}

/// Paragraph and text styles from `office:automatic-styles` and
/// `office:styles`.
#[derive(Default)]
struct Styles {
    text: HashMap<String, Format>,
    /// Paragraph styles that start on a new page.
    page_break: HashMap<String, bool>,
    /// Paragraph style → its parent.
    parent: HashMap<String, String>,
    /// Paragraph style → alignment class.
    align: HashMap<String, &'static str>,
}

impl Styles {
    fn read(&mut self, root: &Element) {
        for group in root
            .elements()
            .filter(|g| g.name == "automatic-styles" || g.name == "styles")
        {
            for s in group.elements().filter(|s| s.name == "style") {
                let Some(name) = s.attr("name") else { continue };
                if let Some(p) = s.attr("parent-style-name") {
                    self.parent.insert(name.to_owned(), p.to_owned());
                }
                if let Some(t) = s.child("text-properties") {
                    let mut f = Format {
                        bold: t.attr("font-weight").is_some_and(|w| {
                            w == "bold" || w.parse::<u32>().is_ok_and(|n| n >= 600)
                        }),
                        italic: t.attr("font-style") == Some("italic"),
                        underline: t.attr("text-underline-style").is_some_and(|u| u != "none"),
                        strike: t
                            .attr("text-line-through-style")
                            .is_some_and(|u| u != "none"),
                        ..Format::default()
                    };
                    if let Some(pos) = t.attr("text-position") {
                        if pos.starts_with("super") || pos.starts_with("33%") {
                            f.sup = true;
                        } else if pos.starts_with("sub") || pos.starts_with('-') {
                            f.sub = true;
                        }
                    }
                    self.text.insert(name.to_owned(), f);
                }
                if let Some(p) = s.child("paragraph-properties") {
                    if p.attr("break-before") == Some("page") {
                        self.page_break.insert(name.to_owned(), true);
                    }
                    match p.attr("text-align") {
                        Some("center") => {
                            self.align.insert(name.to_owned(), " class=\"center\"");
                        }
                        Some("end" | "right") => {
                            self.align.insert(name.to_owned(), " class=\"right\"");
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn breaks(&self, style: &str) -> bool {
        self.page_break.get(style).copied().unwrap_or(false)
    }
}

struct Ctx<'a> {
    zip: &'a ZipArchive<&'a [u8]>,
    styles: Styles,
    notes: usize,
    pictures: usize,
}

/// Appends text with ODF whitespace rules: runs of spaces collapse.
fn push_text(out: &mut String, plain: &mut String, t: &str) {
    let mut prev_space = out.ends_with(' ');
    let mut s = String::new();
    for c in t.chars() {
        if matches!(c, ' ' | '\n' | '\t' | '\r') {
            if !prev_space {
                s.push(' ');
            }
            prev_space = true;
        } else {
            s.push(c);
            prev_space = false;
        }
    }
    plain.push_str(&s);
    out.push_str(&esc(&s));
}

impl Ctx<'_> {
    fn inline(&mut self, b: &mut Builder, e: &Element, out: &mut String) {
        for n in &e.children {
            match n {
                Node::Text(t) => push_text(out, &mut b.plain, t),
                Node::Element(c) => self.inline_element(b, c, out),
            }
        }
    }

    fn inline_element(&mut self, b: &mut Builder, c: &Element, out: &mut String) {
        match c.name.as_str() {
            "span" => {
                let mut inner = String::new();
                self.inline(b, c, &mut inner);
                let f = c
                    .attr("style-name")
                    .and_then(|s| self.styles.text.get(s))
                    .copied()
                    .unwrap_or_default();
                out.push_str(&f.wrap(&inner));
            }
            "a" => {
                let mut inner = String::new();
                self.inline(b, c, &mut inner);
                match c.attr("href") {
                    Some(h) => out.push_str(&format!("<a href=\"{}\">{inner}</a>", esc(h))),
                    None => out.push_str(&inner),
                }
            }
            "s" => {
                let n = c
                    .attr("c")
                    .and_then(|n| n.parse::<usize>().ok())
                    .unwrap_or(1)
                    .min(100);
                out.push_str(&"\u{a0}".repeat(n));
            }
            "tab" => out.push('\u{2003}'),
            "line-break" => out.push_str("<br/>"),
            "bookmark" | "bookmark-start" | "reference-mark" | "reference-mark-start" => {
                if let Some(name) = c.attr("name") {
                    b.anchor(name);
                    out.push_str(&format!("<a id=\"{}\"></a>", esc(name)));
                }
            }
            "note" => {
                self.notes += 1;
                let mark = c
                    .child("note-citation")
                    .map(|m| m.text())
                    .filter(|m| !m.trim().is_empty())
                    .unwrap_or_else(|| self.notes.to_string());
                let mut body = String::new();
                if let Some(nb) = c.child("note-body") {
                    body = self.blocks(b, nb, false);
                }
                let id = format!("note{}", self.notes);
                let link = b.note(&id, mark.trim(), &body);
                out.push_str(&link);
            }
            "frame" => {
                for img in c.elements().filter(|i| i.name == "image") {
                    // Flat documents keep pictures inline, in base64.
                    if let Some(data) = img
                        .child("binary-data")
                        .and_then(|d| fumi_core::base64::decode(&d.text()))
                    {
                        let ext = match data.get(..4) {
                            Some([0x89, b'P', b'N', b'G']) => "png",
                            Some([0xFF, 0xD8, 0xFF, _]) => "jpg",
                            Some(b"GIF8") => "gif",
                            _ => continue,
                        };
                        self.pictures += 1;
                        let p = b.resource(&format!("images/{}.{ext}", self.pictures), data);
                        out.push_str(&format!("<img src=\"{p}\" alt=\"\"/>"));
                        break;
                    }
                    let Some(href) = img.attr("href") else {
                        continue;
                    };
                    if !is_web_image(href) || href.contains("://") {
                        continue;
                    }
                    let path = href.trim_start_matches("./").to_owned();
                    if let Ok(data) = self.zip.read(&path) {
                        let p = b.resource(&path, data.into_owned());
                        let alt = c.attr("name").unwrap_or("");
                        out.push_str(&format!("<img src=\"{}\" alt=\"{}\"/>", esc(&p), esc(alt)));
                        break;
                    }
                }
            }
            "ruby" => {
                let mut base = String::new();
                if let Some(x) = c.child("ruby-base") {
                    self.inline(b, x, &mut base);
                }
                let rt = c.child("ruby-text").map(|x| x.text()).unwrap_or_default();
                out.push_str(&format!("<ruby>{base}<rt>{}</rt></ruby>", esc(&rt)));
            }
            "annotation" | "annotation-end" | "soft-page-break" | "change-start" | "change-end"
            | "tracked-changes" => {}
            // Fields and other inline wrappers: keep their text.
            _ => self.inline(b, c, out),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn blocks(&mut self, b: &mut Builder, parent: &Element, top: bool) -> String {
        let mut html = String::new();
        for e in parent.elements() {
            match e.name.as_str() {
                "h" | "p" => {
                    let style = e.attr("style-name").unwrap_or("");
                    let breaks = self.styles.breaks(style)
                        || self
                            .styles
                            .parent
                            .get(style)
                            .is_some_and(|p| self.styles.breaks(p));
                    if breaks && top {
                        if !html.is_empty() {
                            b.block(&std::mem::take(&mut html));
                        }
                        b.page_break();
                    }
                    let mut inner = String::new();
                    self.inline(b, e, &mut inner);
                    let inner = inner.trim().to_owned();
                    b.plain.push('\n');
                    if e.name == "h" && top {
                        let level = e
                            .attr("outline-level")
                            .and_then(|l| l.parse::<u8>().ok())
                            .unwrap_or(1);
                        let label = strip_tags(&inner);
                        if label.trim().is_empty() {
                            continue;
                        }
                        if !html.is_empty() {
                            b.block(&std::mem::take(&mut html));
                        }
                        b.heading(level, &inner, &label);
                        continue;
                    }
                    if strip_tags(&inner).trim().is_empty() && !inner.contains("<img") {
                        continue;
                    }
                    let class = self
                        .styles
                        .align
                        .get(style)
                        .or_else(|| {
                            self.styles
                                .parent
                                .get(style)
                                .and_then(|p| self.styles.align.get(p))
                        })
                        .copied()
                        .unwrap_or("");
                    html.push_str(&format!("<p{class}>{inner}</p>"));
                    if top {
                        b.block(&std::mem::take(&mut html));
                    }
                }
                "list" => {
                    // Numbered when its style says so; bullets otherwise.
                    let numbered = e
                        .attr("style-name")
                        .is_some_and(|s| s.to_ascii_lowercase().contains("num"));
                    let tag = if numbered { "ol" } else { "ul" };
                    html.push_str(&format!("<{tag}>"));
                    for item in e
                        .elements()
                        .filter(|i| i.name == "list-item" || i.name == "list-header")
                    {
                        let inner = self.blocks(b, item, false);
                        // A single paragraph: drop its <p>.
                        let inner = match inner
                            .strip_prefix("<p>")
                            .and_then(|s| s.strip_suffix("</p>"))
                        {
                            Some(s) if !s.contains("<p") => s.to_owned(),
                            _ => inner,
                        };
                        html.push_str(&format!("<li>{inner}</li>"));
                    }
                    html.push_str(&format!("</{tag}>"));
                    if top {
                        b.block(&std::mem::take(&mut html));
                    }
                }
                "table" => {
                    let mut t = String::from("<table>");
                    let rows: Vec<&Element> = e
                        .elements()
                        .flat_map(|r| {
                            if r.name == "table-row" {
                                vec![r]
                            } else if matches!(
                                r.name.as_str(),
                                "table-header-rows" | "table-rows" | "table-row-group"
                            ) {
                                r.elements().filter(|x| x.name == "table-row").collect()
                            } else {
                                Vec::new()
                            }
                        })
                        .collect();
                    for row in rows {
                        t.push_str("<tr>");
                        for cell in row.elements().filter(|c| c.name == "table-cell") {
                            match cell.attr("number-columns-spanned").filter(|s| *s != "1") {
                                Some(s) => t.push_str(&format!("<td colspan=\"{}\">", esc(s))),
                                None => t.push_str("<td>"),
                            }
                            t.push_str(&self.blocks(b, cell, false));
                            t.push_str("</td>");
                        }
                        t.push_str("</tr>");
                    }
                    t.push_str("</table>");
                    html.push_str(&t);
                    if top {
                        b.block(&std::mem::take(&mut html));
                    }
                }
                "section" | "index-body" | "table-of-content" => {
                    if e.name == "table-of-content" {
                        // Generated contents: the reader has its own.
                        continue;
                    }
                    html.push_str(&self.blocks(b, e, top));
                }
                _ => {}
            }
        }
        if top && !html.is_empty() {
            b.block(&html);
            String::new()
        } else {
            html
        }
    }
}

/// Whether a file is a flat (single XML file) OpenDocument text (`.fodt`).
#[must_use]
pub fn is_fodt(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    head.contains("<office:document ") && head.contains("application/vnd.oasis.opendocument.text")
}

/// Converts an ODT document, zipped or flat (FODT), to an EPUB 3.
pub fn odt_to_epub(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let flat = is_fodt(bytes);
    // A flat document holds everything in one tree; a zipped one splits it
    // into parts, and keeps pictures as files.
    let zip = ZipArchive::new(if flat { &EMPTY_ZIP[..] } else { bytes })
        .map_err(|e| Error::Archive(e.to_string()))?;
    let (content, styles_xml, meta_xml) = if flat {
        let root = tree::parse(&String::from_utf8_lossy(bytes)).map_err(Error::Archive)?;
        (root, None, None)
    } else {
        (
            read_xml(&zip, "content.xml").ok_or(Error::Missing("content.xml"))?,
            read_xml(&zip, "styles.xml"),
            read_xml(&zip, "meta.xml"),
        )
    };
    let mut styles = Styles::default();
    if let Some(s) = &styles_xml {
        styles.read(s);
    }
    styles.read(&content);
    let mut b = Builder::default();
    // Vertical page layouts (縦書き).
    b.vertical = styles_xml
        .as_ref()
        .unwrap_or(&content)
        .find("page-layout-properties")
        .and_then(|p| p.attr("writing-mode"))
        .is_some_and(|w| w.starts_with("tb"));
    if let Some(meta) = meta_xml.as_ref().unwrap_or(&content).find("meta").map(|x| {
        x.elements()
            .map(|e| (e.name.clone(), e.text()))
            .collect::<Vec<_>>()
    }) {
        for (name, text) in meta {
            let t = text.trim().to_owned();
            if t.is_empty() {
                continue;
            }
            match name.as_str() {
                "title" => b.title = t,
                "creator" | "initial-creator" if b.authors.is_empty() => b.authors.push(t),
                "language" => b.language = t,
                _ => {}
            }
        }
    }
    let text = content
        .child("body")
        .and_then(|body| body.child("text"))
        .ok_or(Error::Missing("office:text"))?;
    let mut ctx = Ctx {
        zip: &zip,
        styles,
        notes: 0,
        pictures: 0,
    };
    ctx.blocks(&mut b, text, true);
    Ok(b.finish().to_epub())
}

/// An end-of-central-directory record alone.
const EMPTY_ZIP: [u8; 22] = [
    b'P', b'K', 5, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
