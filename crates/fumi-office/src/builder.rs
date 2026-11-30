//! Collects converted content into chapters, notes and resources, and
//! packages them as an EPUB.

use fumi_text::{DOCUMENT_TAIL, Package, Resource, Section, document_head, escape};

/// Sections longer than this are split at the next paragraph.
const MAX_SECTION: usize = 128 * 1024;

const CSS: &str = "body{margin:0 1em}p{margin:.4em 0;text-align:justify}h1,h2,h3{margin:1.2em 0 .6em}table{border-collapse:collapse;margin:.5em 0}td,th{border:1px solid;padding:.2em .4em;vertical-align:top}img{max-width:100%;max-height:100%}aside{margin:.5em 0}.center{text-align:center}.right{text-align:end}";
const CSS_VERTICAL: &str = "html{writing-mode:vertical-rl;-webkit-writing-mode:vertical-rl}";

/// Path of the notes document.
pub(crate) const NOTES: &str = "fumi-notes.xhtml";

#[derive(Debug, Default)]
pub(crate) struct Builder {
    pub title: String,
    pub authors: Vec<String>,
    pub language: String,
    pub vertical: bool,
    sections: Vec<String>,
    cur: String,
    /// `(level, label, section, id)`.
    toc: Vec<(u8, String, usize, String)>,
    pub resources: Vec<Resource>,
    /// Footnotes and endnotes: `(id, html)`.
    notes: Vec<(String, String)>,
    /// Bookmark ids and the section they are in.
    anchors: Vec<(String, usize)>,
    headings: usize,
    /// All the text, for guessing the language.
    pub plain: String,
}

impl Builder {
    /// Starts a new section unless the current one is empty.
    pub fn page_break(&mut self) {
        if !self.cur.trim().is_empty() {
            self.sections.push(std::mem::take(&mut self.cur));
        }
    }

    /// Appends a block (paragraph, table, list…).
    pub fn block(&mut self, html: &str) {
        if self.cur.len() > MAX_SECTION {
            self.page_break();
        }
        self.cur.push_str(html);
        self.cur.push('\n');
    }

    /// Appends a heading. Level 1 headings start a new section.
    pub fn heading(&mut self, level: u8, inner: &str, label: &str) {
        let level = level.clamp(1, 6);
        if level == 1 {
            self.page_break();
        }
        self.headings += 1;
        let id = format!("fumi-h{}", self.headings);
        self.cur
            .push_str(&format!("<h{level} id=\"{id}\">{inner}</h{level}>\n"));
        let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
        if !label.is_empty() && level <= 3 {
            self.toc.push((level, label, self.sections.len(), id));
        }
    }

    /// Records a bookmark in the current section.
    pub fn anchor(&mut self, id: &str) {
        self.anchors.push((id.to_owned(), self.sections.len()));
    }

    /// Adds a note; returns the link to put where it is referenced.
    pub fn note(&mut self, id: &str, mark: &str, body: &str) -> String {
        let mut a = format!(
            "<sup><a epub:type=\"noteref\" role=\"doc-noteref\" id=\"ref-{id}\" href=\"{NOTES}#{id}\">"
        );
        escape(&mut a, mark);
        a.push_str("</a></sup>");
        self.notes.push((
            id.to_owned(),
            format!(
                "<aside epub:type=\"footnote\" role=\"doc-footnote\" id=\"{id}\"><p class=\"mark\">{}</p>{body}</aside>",
                {
                    let mut m = String::new();
                    escape(&mut m, mark);
                    m
                }
            ),
        ));
        a
    }

    /// Adds a resource and returns its path.
    pub fn resource(&mut self, path: &str, data: Vec<u8>) -> String {
        if !self.resources.iter().any(|r| r.path == path) {
            self.resources.push(Resource {
                path: path.to_owned(),
                data,
            });
        }
        path.to_owned()
    }

    pub fn finish(mut self) -> Package {
        self.page_break();
        if self.sections.is_empty() {
            self.sections.push(String::new());
        }
        if self.language.is_empty() {
            fumi_text::guess_language(&self.plain).clone_into(&mut self.language);
        }
        let lang = if self.language.is_empty() {
            "und".to_owned()
        } else {
            self.language.clone()
        };
        let css = if self.vertical {
            format!("{CSS}{CSS_VERTICAL}")
        } else {
            CSS.to_owned()
        };
        let path = |i: usize| format!("fumi-section-{i}.xhtml");
        let anchors = std::mem::take(&mut self.anchors);
        let mut sections: Vec<Section> = self
            .sections
            .iter()
            .enumerate()
            .map(|(i, body)| {
                let mut content = document_head(&self.title, &self.language, &css);
                content.push_str(&rewrite_links(body, i, &anchors));
                content.push_str(DOCUMENT_TAIL);
                Section {
                    path: path(i),
                    content,
                }
            })
            .collect();
        if !self.notes.is_empty() {
            let mut content = document_head(&self.title, &self.language, &css);
            for (_, html) in &self.notes {
                content.push_str(html);
                content.push('\n');
            }
            content.push_str(DOCUMENT_TAIL);
            sections.push(Section {
                path: NOTES.into(),
                content,
            });
        }
        let flat: Vec<(u8, String, String)> = self
            .toc
            .iter()
            .map(|(l, label, s, id)| (*l, label.clone(), format!("{}#{id}", path(*s))))
            .collect();
        Package {
            title: self.title,
            authors: self.authors,
            language: lang,
            sections,
            toc: Package::toc_tree(&flat),
            resources: self.resources,
            page_progression: if self.vertical {
                "rtl".into()
            } else {
                String::new()
            },
        }
    }
}

/// Points `href="#id"` links at the section holding `id`.
fn rewrite_links(body: &str, section: usize, anchors: &[(String, usize)]) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(p) = rest.find("href=\"#") {
        out.push_str(&rest[..p + 6]);
        let after = &rest[p + 7..];
        let end = after.find('"').unwrap_or(after.len());
        let id = &after[..end];
        if let Some((_, s)) = anchors.iter().find(|(a, _)| a == id)
            && *s != section
        {
            out.push_str(&format!("fumi-section-{s}.xhtml"));
        }
        out.push('#');
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Escapes text for XHTML.
pub(crate) fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    escape(&mut o, s);
    o
}

/// The text of an XHTML fragment without tags.
pub(crate) fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        rest = rest[lt..].find('>').map_or("", |gt| &rest[lt + gt + 1..]);
    }
    out.push_str(rest);
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
}

/// Character formatting of a run.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Format {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub sup: bool,
    pub sub: bool,
}

impl Format {
    /// Wraps escaped `html` in the tags of this format.
    pub fn wrap(self, html: &str) -> String {
        if html.is_empty() {
            return String::new();
        }
        let mut open = String::new();
        let mut close = String::new();
        for (on, tag) in [
            (self.bold, "b"),
            (self.italic, "i"),
            (self.underline, "u"),
            (self.strike, "s"),
            (self.sup, "sup"),
            (self.sub, "sub"),
        ] {
            if on {
                open.push_str(&format!("<{tag}>"));
                close.insert_str(0, &format!("</{tag}>"));
            }
        }
        format!("{open}{html}{close}")
    }
}

/// Media type extension check for images worth keeping.
pub(crate) fn is_web_image(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    [
        ".png", ".jpg", ".jpeg", ".gif", ".webp", ".svg", ".bmp", ".avif",
    ]
    .iter()
    .any(|e| p.ends_with(e))
}
