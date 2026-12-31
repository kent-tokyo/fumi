//! Word documents (DOCX, Office Open XML) to EPUB.

use std::cell::Cell;
use std::collections::HashMap;

use fumi_core::zip::ZipArchive;

use crate::Error;
use crate::builder::{Builder, Format, esc, is_web_image, strip_tags};
use fumi_core::xml::tree::{self, Element, Node};

/// What the converter needs from the package besides the body.
struct Ctx<'a> {
    zip: &'a ZipArchive<&'a [u8]>,
    /// Relationship id → target (relative to `word/`, or a URL).
    rels: HashMap<String, (String, bool)>,
    /// Paragraph style id → heading level (0 for Title).
    heading_styles: HashMap<String, u8>,
    /// Character style id → its formatting.
    char_styles: HashMap<String, Format>,
    /// numId → list kind per level ("ul" or "ol").
    lists: HashMap<String, Vec<&'static str>>,
    footnotes: HashMap<String, Element>,
    endnotes: HashMap<String, Element>,
    /// Where the main document lives (`word/`).
    dir: String,
    /// Set while a note is written: notes do not have notes of their own,
    /// and one that refers to itself would never end.
    in_note: Cell<bool>,
}

fn read_xml(zip: &ZipArchive<&[u8]>, path: &str) -> Option<Element> {
    let bytes = zip.read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    tree::parse(&text).ok()
}

fn on(e: Option<&Element>) -> bool {
    e.is_some_and(|e| !matches!(e.attr("val"), Some("0" | "false" | "off" | "none")))
}

fn run_format(rpr: Option<&Element>, styles: &HashMap<String, Format>) -> Format {
    let Some(rpr) = rpr else {
        return Format::default();
    };
    let mut f = rpr
        .child("rStyle")
        .and_then(|s| s.attr("val"))
        .and_then(|id| styles.get(id).copied())
        .unwrap_or_default();
    if rpr.child("b").is_some() {
        f.bold = on(rpr.child("b"));
    }
    if rpr.child("i").is_some() {
        f.italic = on(rpr.child("i"));
    }
    if rpr.child("u").is_some() {
        f.underline = on(rpr.child("u"));
    }
    if rpr.child("strike").is_some() || rpr.child("dstrike").is_some() {
        f.strike = on(rpr.child("strike").or_else(|| rpr.child("dstrike")));
    }
    match rpr.child("vertAlign").and_then(|v| v.attr("val")) {
        Some("superscript") => f.sup = true,
        Some("subscript") => f.sub = true,
        _ => {}
    }
    f
}

fn resolve(dir: &str, target: &str) -> String {
    let target = target
        .strip_prefix('/')
        .map_or_else(|| format!("{dir}{target}"), str::to_owned);
    // Collapse "a/../b".
    let mut parts: Vec<&str> = Vec::new();
    for p in target.split('/') {
        match p {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            p => parts.push(p),
        }
    }
    parts.join("/")
}

impl Ctx<'_> {
    /// An image by relationship id, added to the book; returns its path.
    fn image(&self, b: &mut Builder, rid: &str) -> Option<String> {
        let (target, external) = self.rels.get(rid)?;
        if *external || !is_web_image(target) {
            return None;
        }
        let path = resolve(&self.dir, target);
        let data = self.zip.read(&path).ok()?.into_owned();
        Some(b.resource(&path, data))
    }

    /// Inline content of a paragraph (or hyperlink, run container…).
    fn inline(&self, b: &mut Builder, e: &Element, out: &mut String) {
        for c in e.elements() {
            match c.name.as_str() {
                "r" => self.run(b, c, out),
                "hyperlink" => {
                    let href = c
                        .attr("id")
                        .and_then(|id| self.rels.get(id))
                        .map(|(t, _)| t.clone())
                        .or_else(|| c.attr("anchor").map(|a| format!("#{a}")));
                    let mut inner = String::new();
                    self.inline(b, c, &mut inner);
                    match href {
                        Some(h) => out.push_str(&format!("<a href=\"{}\">{inner}</a>", esc(&h))),
                        None => out.push_str(&inner),
                    }
                }
                "bookmarkStart" => {
                    if let Some(name) = c.attr("name").filter(|n| !n.starts_with("_GoBack")) {
                        b.anchor(name);
                        out.push_str(&format!("<a id=\"{}\"></a>", esc(name)));
                    }
                }
                "ins" | "smartTag" | "fldSimple" | "customXml" | "sdt" | "sdtContent" | "dir"
                | "bdo" => self.inline(b, c, out),
                "ruby" => {
                    let mut base = String::new();
                    let mut rt = String::new();
                    if let Some(x) = c.child("rubyBase") {
                        self.inline(b, x, &mut base);
                    }
                    if let Some(x) = c.child("rt") {
                        self.inline(b, x, &mut rt);
                    }
                    out.push_str(&format!(
                        "<ruby>{base}<rt>{}</rt></ruby>",
                        strip_tags_keep(&rt)
                    ));
                }
                "oMath" | "oMathPara" => out.push_str(&esc(&c.text())),
                _ => {}
            }
        }
    }

    fn run(&self, b: &mut Builder, r: &Element, out: &mut String) {
        let fmt = run_format(r.child("rPr"), &self.char_styles);
        let mut text = String::new();
        for c in r.elements() {
            match c.name.as_str() {
                "t" => {
                    let t = c.text();
                    b.plain.push_str(&t);
                    text.push_str(&esc(&t));
                }
                "tab" | "ptab" => text.push('\u{2003}'),
                // A page break starts a new section (see `blocks`); inside
                // the paragraph it is a line break.
                "br" | "cr" => text.push_str("<br/>"),
                "noBreakHyphen" => text.push('\u{2011}'),
                "softHyphen" => text.push('\u{ad}'),
                "sym" => {
                    if let Some(ch) = c
                        .attr("char")
                        .and_then(|h| u32::from_str_radix(h, 16).ok())
                        .map(|v| {
                            if (0xF000..=0xF0FF).contains(&v) {
                                v - 0xF000
                            } else {
                                v
                            }
                        })
                        .and_then(char::from_u32)
                    {
                        text.push_str(&esc(&ch.to_string()));
                    }
                }
                "drawing" | "pict" | "object" => {
                    let rid = c
                        .find("blip")
                        .and_then(|bl| bl.attr("embed"))
                        .or_else(|| c.find("imagedata").and_then(|i| i.attr("id")));
                    if let Some(path) = rid.and_then(|rid| self.image(b, rid)) {
                        let alt = c.find("docPr").and_then(|d| d.attr("descr")).unwrap_or("");
                        text.push_str(&format!(
                            "<img src=\"{}\" alt=\"{}\"/>",
                            esc(&path),
                            esc(alt)
                        ));
                    }
                }
                "ruby" => {
                    out.push_str(&fmt.wrap(&text));
                    text.clear();
                    let mut base = String::new();
                    let mut rt = String::new();
                    if let Some(x) = c.child("rubyBase") {
                        self.inline(b, x, &mut base);
                    }
                    if let Some(x) = c.child("rt") {
                        self.inline(b, x, &mut rt);
                    }
                    out.push_str(&format!(
                        "<ruby>{base}<rt>{}</rt></ruby>",
                        strip_tags_keep(&rt)
                    ));
                }
                "footnoteReference" | "endnoteReference" if !self.in_note.get() => {
                    let foot = c.name == "footnoteReference";
                    let Some(id) = c.attr("id") else { continue };
                    let notes = if foot {
                        &self.footnotes
                    } else {
                        &self.endnotes
                    };
                    let Some(note) = notes.get(id) else { continue };
                    let mut body = String::new();
                    self.in_note.set(true);
                    for p in note.elements().filter(|p| p.name == "p") {
                        let mut inner = String::new();
                        self.inline(b, p, &mut inner);
                        body.push_str(&format!("<p>{inner}</p>"));
                    }
                    self.in_note.set(false);
                    let key = format!("{}{id}", if foot { "fn" } else { "en" });
                    let mark = if foot {
                        id.to_owned()
                    } else {
                        format!("e{id}")
                    };
                    out.push_str(&fmt.wrap(&text));
                    text.clear();
                    let link = b.note(&key, &mark, &body);
                    out.push_str(&link);
                }
                _ => {}
            }
        }
        out.push_str(&fmt.wrap(&text));
    }

    /// Block content: paragraphs, tables, content controls.
    #[allow(clippy::too_many_lines)]
    fn blocks(
        &self,
        b: &mut Builder,
        parent: &Element,
        list: &mut Vec<&'static str>,
        top: bool,
    ) -> String {
        let mut html = String::new();
        let close_lists = |list: &mut Vec<&'static str>, html: &mut String| {
            while let Some(t) = list.pop() {
                html.push_str(&format!("</{t}>"));
            }
        };
        for e in parent.elements() {
            match e.name.as_str() {
                "p" => {
                    let ppr = e.child("pPr");
                    let style = ppr
                        .and_then(|p| p.child("pStyle"))
                        .and_then(|s| s.attr("val"))
                        .unwrap_or("");
                    let level = self.heading_styles.get(style).copied().or_else(|| {
                        ppr.and_then(|p| p.child("outlineLvl"))
                            .and_then(|o| o.attr("val"))
                            .and_then(|v| v.parse::<u8>().ok())
                            .filter(|&v| v < 9)
                            .map(|v| v + 1)
                    });
                    let page_before = ppr
                        .and_then(|p| p.child("pageBreakBefore"))
                        .is_some_and(|p| on(Some(p)))
                        || e.elements().any(|r| {
                            r.name == "r"
                                && r.elements()
                                    .any(|br| br.name == "br" && br.attr("type") == Some("page"))
                        });
                    let mut inner = String::new();
                    self.inline(b, e, &mut inner);
                    let inner = inner.replace("<br/><br/>", "<br/>");
                    if page_before && top {
                        if !html.is_empty() {
                            close_lists(list, &mut html);
                            b.block(&std::mem::take(&mut html));
                        }
                        b.page_break();
                    }
                    let inner = inner.trim_start_matches("<br/>").to_owned();
                    let class = match ppr.and_then(|p| p.child("jc")).and_then(|j| j.attr("val")) {
                        Some("center") => " class=\"center\"",
                        Some("right" | "end") => " class=\"right\"",
                        _ => "",
                    };
                    let num = ppr.and_then(|p| p.child("numPr"));
                    if let (Some(level), true) = (level, top) {
                        close_lists(list, &mut html);
                        if !html.is_empty() {
                            b.block(&std::mem::take(&mut html));
                        }
                        let label = strip_tags(&inner);
                        if label.trim().is_empty() {
                            continue;
                        }
                        if level == 0 {
                            b.block(&format!("<h1 class=\"center\">{inner}</h1>"));
                            if b.title.is_empty() {
                                b.title = label.trim().to_owned();
                            }
                        } else {
                            b.heading(level, &inner, &label);
                        }
                        b.plain.push('\n');
                        continue;
                    }
                    if let Some(num) = num {
                        let ilvl = num
                            .child("ilvl")
                            .and_then(|i| i.attr("val"))
                            .and_then(|v| v.parse::<usize>().ok())
                            .unwrap_or(0)
                            .min(8);
                        let kinds = num
                            .child("numId")
                            .and_then(|n| n.attr("val"))
                            .and_then(|id| self.lists.get(id));
                        if let Some(kinds) = kinds {
                            while list.len() > ilvl + 1 {
                                let t = list.pop().unwrap_or("ul");
                                html.push_str(&format!("</{t}>"));
                            }
                            while list.len() < ilvl + 1 {
                                let t = kinds.get(list.len()).copied().unwrap_or("ul");
                                html.push_str(&format!("<{t}>"));
                                list.push(t);
                            }
                            html.push_str(&format!("<li>{inner}</li>"));
                            b.plain.push('\n');
                            continue;
                        }
                    }
                    close_lists(list, &mut html);
                    if strip_tags(&inner).trim().is_empty() && !inner.contains("<img") {
                        continue;
                    }
                    html.push_str(&format!("<p{class}>{inner}</p>"));
                    b.plain.push('\n');
                    if top {
                        b.block(&std::mem::take(&mut html));
                    }
                }
                "tbl" => {
                    close_lists(list, &mut html);
                    let mut t = String::from("<table>");
                    for tr in e.elements().filter(|r| r.name == "tr") {
                        t.push_str("<tr>");
                        for tc in tr.elements().filter(|c| c.name == "tc") {
                            let span = tc
                                .child("tcPr")
                                .and_then(|p| p.child("gridSpan"))
                                .and_then(|g| g.attr("val"))
                                .filter(|v| *v != "1");
                            match span {
                                Some(s) => t.push_str(&format!("<td colspan=\"{}\">", esc(s))),
                                None => t.push_str("<td>"),
                            }
                            let mut inner_list = Vec::new();
                            t.push_str(&self.blocks(b, tc, &mut inner_list, false));
                            for k in inner_list.into_iter().rev() {
                                t.push_str(&format!("</{k}>"));
                            }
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
                "sdt" | "sdtContent" | "customXml" | "ins" => {
                    // The nested call writes its own blocks, so write ours first.
                    if top && !html.is_empty() {
                        close_lists(list, &mut html);
                        b.block(&std::mem::take(&mut html));
                    }
                    if let Some(content) = e.child("sdtContent") {
                        html.push_str(&self.blocks(b, content, list, top));
                    } else {
                        html.push_str(&self.blocks(b, e, list, top));
                    }
                }
                _ => {}
            }
        }
        if top {
            close_lists(list, &mut html);
            if !html.is_empty() {
                b.block(&html);
            }
            String::new()
        } else {
            html
        }
    }
}

/// Ruby text as plain escaped text.
fn strip_tags_keep(s: &str) -> String {
    esc(&strip_tags(s))
}

fn relationships(zip: &ZipArchive<&[u8]>, path: &str) -> HashMap<String, (String, bool)> {
    let mut out = HashMap::new();
    if let Some(root) = read_xml(zip, path) {
        for r in root.elements().filter(|r| r.name == "Relationship") {
            if let (Some(id), Some(target)) = (r.attr("Id"), r.attr("Target")) {
                out.insert(
                    id.to_owned(),
                    (target.to_owned(), r.attr("TargetMode") == Some("External")),
                );
            }
        }
    }
    out
}

/// Converts a DOCX document to an EPUB 3.
pub fn docx_to_epub(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    Ok(convert(bytes)?.to_epub())
}

/// Whether a ZIP is a Word document.
#[must_use]
pub fn is_docx(zip: &ZipArchive<&[u8]>) -> bool {
    zip.entry("word/document.xml").is_some()
        || zip
            .read("[Content_Types].xml")
            .is_ok_and(|c| String::from_utf8_lossy(&c).contains("wordprocessingml.document.main"))
}

fn convert(bytes: &[u8]) -> Result<fumi_text::Package, Error> {
    let zip = ZipArchive::new(bytes).map_err(|e| Error::Archive(e.to_string()))?;
    // The main document, from the package relationships.
    let main = relationships(&zip, "_rels/.rels")
        .into_values()
        .map(|(t, _)| t.trim_start_matches('/').to_owned())
        .find(|t| t.ends_with(".xml") && zip.entry(t).is_some() && t.contains("document"))
        .unwrap_or_else(|| "word/document.xml".into());
    let doc = read_xml(&zip, &main).ok_or(Error::Missing("word/document.xml"))?;
    let (dir, file) = main
        .rsplit_once('/')
        .map_or((String::new(), main.as_str()), |(d, f)| {
            (format!("{d}/"), f)
        });
    let rels = relationships(&zip, &format!("{dir}_rels/{file}.rels"));

    // Styles: headings by name or outline level, character styles.
    let mut heading_styles = HashMap::new();
    let mut char_styles = HashMap::new();
    let mut style_language = String::new();
    let mut language = String::new();
    if let Some(styles) = read_xml(&zip, &format!("{dir}styles.xml")) {
        if let Some(lang) = styles.child("docDefaults").and_then(|d| d.find("lang")) {
            // East Asian documents name their language separately.
            if let Some(v) = lang.attr("val").or_else(|| lang.attr("eastAsia")) {
                v.clone_into(&mut style_language);
            }
        }
        for s in styles.elements().filter(|s| s.name == "style") {
            let Some(id) = s.attr("styleId") else {
                continue;
            };
            let name = s
                .child("name")
                .and_then(|n| n.attr("val"))
                .unwrap_or("")
                .to_ascii_lowercase();
            match s.attr("type") {
                Some("paragraph") => {
                    let level = if name == "title" {
                        Some(0)
                    } else if let Some(n) = name.strip_prefix("heading ") {
                        n.trim().parse::<u8>().ok()
                    } else {
                        s.child("pPr")
                            .and_then(|p| p.child("outlineLvl"))
                            .and_then(|o| o.attr("val"))
                            .and_then(|v| v.parse::<u8>().ok())
                            .filter(|&v| v < 9)
                            .map(|v| v + 1)
                    };
                    if let Some(l) = level {
                        heading_styles.insert(id.to_owned(), l);
                    }
                }
                Some("character") => {
                    char_styles.insert(id.to_owned(), run_format(s.child("rPr"), &HashMap::new()));
                }
                _ => {}
            }
        }
    }
    // Lists: bullet or numbered, per level.
    let mut lists = HashMap::new();
    if let Some(numbering) = read_xml(&zip, &format!("{dir}numbering.xml")) {
        let mut abstracts: HashMap<String, Vec<&'static str>> = HashMap::new();
        for a in numbering.elements().filter(|a| a.name == "abstractNum") {
            let Some(id) = a.attr("abstractNumId") else {
                continue;
            };
            let kinds = a
                .elements()
                .filter(|l| l.name == "lvl")
                .map(|l| match l.child("numFmt").and_then(|f| f.attr("val")) {
                    Some("bullet" | "none") | None => "ul",
                    Some(_) => "ol",
                })
                .collect();
            abstracts.insert(id.to_owned(), kinds);
        }
        for n in numbering.elements().filter(|n| n.name == "num") {
            if let (Some(id), Some(a)) = (
                n.attr("numId"),
                n.child("abstractNumId").and_then(|a| a.attr("val")),
            ) && let Some(k) = abstracts.get(a)
            {
                lists.insert(id.to_owned(), k.clone());
            }
        }
    }
    let notes = |name: &str, tag: &str| {
        let mut out = HashMap::new();
        if let Some(root) = read_xml(&zip, &format!("{dir}{name}")) {
            for n in root.children.into_iter().filter_map(|n| match n {
                Node::Element(e) if e.name == tag => Some(e),
                _ => None,
            }) {
                if n.attr("type").is_none_or(|t| t == "normal")
                    && let Some(id) = n.attr("id").map(str::to_owned)
                {
                    out.insert(id, n);
                }
            }
        }
        out
    };
    let ctx = Ctx {
        zip: &zip,
        rels,
        heading_styles,
        char_styles,
        lists,
        footnotes: notes("footnotes.xml", "footnote"),
        endnotes: notes("endnotes.xml", "endnote"),
        dir: dir.clone(),
        in_note: Cell::new(false),
    };

    let mut b = Builder::default();
    if let Some(core) = read_xml(&zip, "docProps/core.xml") {
        for e in core.elements() {
            let t = e.text().trim().to_owned();
            if t.is_empty() {
                continue;
            }
            match e.name.as_str() {
                "title" => b.title = t,
                "creator" => b.authors.push(t),
                "language" => language = t,
                _ => {}
            }
        }
    }
    let body = doc.child("body").ok_or(Error::Missing("w:body"))?;
    // Vertical writing (縦書き) sections.
    b.vertical = body
        .find("textDirection")
        .and_then(|t| t.attr("val"))
        .is_some_and(|v| matches!(v, "tbRl" | "tbRlV" | "tb"));
    let mut list = Vec::new();
    ctx.blocks(&mut b, body, &mut list, true);
    // The document's language, else the one its text reads as, else the
    // default from the styles (which Word fills in from the installation).
    if language.is_empty() {
        fumi_text::guess_language(&b.plain).clone_into(&mut language);
    }
    if language.is_empty() {
        language = style_language;
    }
    b.language = language;
    Ok(b.finish())
}
