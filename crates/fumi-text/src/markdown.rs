//! Markdown to EPUB, with pulldown-cmark.

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd, html};

use crate::epub::{DOCUMENT_TAIL, Package, Section, document_head};
use crate::lang::{guess_language, is_cjk_language};
use crate::stem;

const CSS: &str = "body{margin:0 1em}p{text-align:justify;hyphens:auto;-webkit-hyphens:auto}pre{white-space:pre-wrap}code{font-family:ui-monospace,monospace}table{border-collapse:collapse}th,td{border:1px solid;padding:.2em .5em}blockquote{margin-inline:1.5em}img{max-width:100%}";

/// Metadata from YAML front matter (`title:`, `author:`, `lang:`), and the
/// text after it.
fn front_matter(text: &str) -> (Vec<(String, String)>, &str) {
    let Some(rest) = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
    else {
        return (Vec::new(), text);
    };
    let mut fields = Vec::new();
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        at += line.len();
        let l = line.trim_end();
        if l == "---" || l == "..." {
            return (fields, &rest[at..]);
        }
        if let Some((k, v)) = l.split_once(':') {
            let v = v.trim().trim_matches(['"', '\'']);
            fields.push((k.trim().to_ascii_lowercase(), v.to_owned()));
        }
    }
    (Vec::new(), text)
}

/// A converted Markdown book.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkdownBook {
    /// Title.
    pub title: String,
    /// Author.
    pub author: String,
    /// Language.
    pub language: String,
    /// One HTML body fragment per top-level chapter.
    pub sections: Vec<String>,
    /// `(level, label, section index, id)`.
    pub toc: Vec<(u8, String, usize, String)>,
}

fn level_no(l: HeadingLevel) -> u8 {
    match l {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// Parses Markdown. `name` (a file name, may be empty) is a fallback for
/// the title.
#[must_use]
pub fn parse_markdown(text: &str, name: &str) -> MarkdownBook {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let (fields, body) = front_matter(text);
    let field = |k: &str| {
        fields
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_HEADING_ATTRIBUTES;
    let events: Vec<Event> = Parser::new_ext(body, opts).collect();

    // Split at H1, or at H2 when there is at most one H1 (the title).
    let count = |lv: HeadingLevel| {
        events
            .iter()
            .filter(|e| matches!(e, Event::Start(Tag::Heading { level, .. }) if *level == lv))
            .count()
    };
    let split = if count(HeadingLevel::H1) > 1 { 1 } else { 2 };

    let mut book = MarkdownBook::default();
    let mut first_h1 = String::new();
    let mut chunks: Vec<Vec<Event>> = vec![Vec::new()];
    let mut heading: Option<(u8, String, String)> = None;
    let mut n = 0usize;
    for e in events {
        match e {
            Event::Start(Tag::Heading {
                level,
                id,
                classes,
                attrs,
            }) => {
                let lv = level_no(level);
                if lv <= split && chunks.last().is_some_and(|c| !c.is_empty()) {
                    chunks.push(Vec::new());
                }
                n += 1;
                let id = id.unwrap_or_else(|| format!("h{n}").into());
                heading = Some((lv, String::new(), id.to_string()));
                if let Some(c) = chunks.last_mut() {
                    c.push(Event::Start(Tag::Heading {
                        level,
                        id: Some(id),
                        classes,
                        attrs,
                    }));
                }
            }
            Event::End(TagEnd::Heading(level)) => {
                if let Some((lv, label, id)) = heading.take() {
                    if lv == 1 && first_h1.is_empty() {
                        first_h1.clone_from(&label);
                    }
                    if lv <= split + 1 {
                        book.toc
                            .push((lv, label.trim().to_owned(), chunks.len() - 1, id));
                    }
                }
                if let Some(c) = chunks.last_mut() {
                    c.push(Event::End(TagEnd::Heading(level)));
                }
            }
            e => {
                if let Some((_, label, _)) = heading.as_mut()
                    && let Event::Text(t) | Event::Code(t) = &e
                {
                    label.push_str(t);
                }
                if let Some(c) = chunks.last_mut() {
                    c.push(e);
                }
            }
        }
    }
    for c in chunks {
        let mut s = String::new();
        html::push_html(&mut s, c.into_iter());
        book.sections.push(s);
    }
    book.title = field("title");
    if book.title.is_empty() {
        book.title = first_h1;
    }
    if book.title.is_empty() {
        book.title = stem(name);
    }
    book.author = field("author");
    book.language = field("lang");
    if book.language.is_empty() {
        book.language = field("language");
    }
    if book.language.is_empty() {
        guess_language(body).clone_into(&mut book.language);
    }
    book
}

impl MarkdownBook {
    /// The book as an EPUB package.
    #[must_use]
    pub fn to_package(&self) -> Package {
        let path = |i: usize| format!("fumi-section-{i}.xhtml");
        let css = if is_cjk_language(&self.language) {
            "body{margin:0 1em}pre{white-space:pre-wrap}table{border-collapse:collapse}th,td{border:1px solid;padding:.2em .5em}img{max-width:100%}"
        } else {
            CSS
        };
        let sections = self
            .sections
            .iter()
            .enumerate()
            .map(|(i, body)| {
                let mut content = document_head(&self.title, &self.language, css);
                content.push_str(body);
                content.push_str(DOCUMENT_TAIL);
                Section {
                    path: path(i),
                    content,
                }
            })
            .collect();
        let flat: Vec<(u8, String, String)> = self
            .toc
            .iter()
            .map(|(lv, label, s, id)| (*lv, label.clone(), format!("{}#{id}", path(*s))))
            .collect();
        Package {
            title: self.title.clone(),
            authors: if self.author.is_empty() {
                Vec::new()
            } else {
                vec![self.author.clone()]
            },
            language: if self.language.is_empty() {
                "und".into()
            } else {
                self.language.clone()
            },
            sections,
            toc: Package::toc_tree(&flat),
            resources: Vec::new(),
            page_progression: String::new(),
        }
    }
}

/// Converts Markdown to an EPUB 3. `name` (a file name, may be empty) is a
/// fallback for the title.
#[must_use]
pub fn markdown_to_epub(text: &str, name: &str) -> Vec<u8> {
    parse_markdown(text, name).to_package().to_epub()
}
